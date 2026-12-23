//! "Exportar em .md": o texto do PDF num arquivo Markdown, ao lado do original. Só lê o PDF, então serve até para os
//! assinados. As linhas da página voltam a ser parágrafos, e cada página fica indicada, para se poder citar.

use crate::arquivos::Estado;
use crate::camada::{Documento, Situacao};
use crate::copia::{entregar, Provisorio};
use crate::erro::{erro, Resultado};
use crate::paginas::{textos, Palavra};
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize, Default, Debug)]
pub struct Exportado {
    /// Nome do arquivo criado. Ausente se o PDF não tem texto nenhum.
    pub nome: Option<String>,
    pub paginas: i32,
    /// Páginas sem texto, a partir de 1.
    pub sem_texto: Vec<i32>,
    pub nome_encurtado: bool,
}

/// Uma linha da página. Medidas em frações da largura da página, para que altura e largura se comparem.
#[derive(Clone, Debug)]
struct Linha {
    texto: String,
    x: [f32; 2],
    y: [f32; 2],
}

impl Linha {
    fn alto(&self) -> f32 {
        self.y[1] - self.y[0]
    }
}

fn mediana(v: impl Iterator<Item = f32>) -> f32 {
    let mut v: Vec<f32> = v.collect();
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn linhas(proporcao: f32, palavras: &[Palavra]) -> Vec<Linha> {
    let mut saida: Vec<Linha> = vec![];
    for grupo in palavras.chunk_by(|a, b| a.l == b.l) {
        let menor = |f: fn(&Palavra) -> f32| grupo.iter().map(f).fold(f32::MAX, f32::min);
        let maior = |f: fn(&Palavra) -> f32| grupo.iter().map(f).fold(0.0, f32::max);
        let textos: Vec<&str> = grupo.iter().map(|p| p.t.as_str()).collect();
        let l = Linha {
            texto: textos.join(" "),
            x: [menor(|p| p.x), maior(|p| p.x + p.w)],
            y: [menor(|p| p.y) * proporcao, maior(|p| p.y + p.h) * proporcao],
        };
        // Pedaços da mesma linha, que o PDF separou por causa de um espaço maior.
        match saida.last_mut() {
            Some(a)
                if l.x[0] >= a.x[1]
                    && l.x[0] - a.x[1] < 4.0 * a.alto()
                    && l.y[1].min(a.y[1]) - l.y[0].max(a.y[0]) > 0.6 * a.alto().min(l.alto()) =>
            {
                a.texto.push(' ');
                a.texto.push_str(&l.texto);
                (a.x[1], a.y) = (l.x[1], [a.y[0].min(l.y[0]), a.y[1].max(l.y[1])]);
            }
            _ => saida.push(l),
        }
    }
    saida
}

/// Pronomes que vêm depois do hífen. "Tornar-" no fim da linha e "se" na outra são "tornar-se", e não "tornarse".
const PRONOMES: [&str; 20] = [
    "me", "te", "se", "lhe", "lhes", "nos", "vos", "lo", "la", "los", "las", "no", "na", "nas",
    "o", "a", "os", "as", "ia", "ei",
];

fn juntar(texto: &mut String, linha: &str) {
    let hifen = texto.ends_with(['-', '\u{ad}', '\u{2010}'])
        && texto.chars().rev().nth(1).is_some_and(char::is_alphabetic);
    if !hifen || !linha.starts_with(char::is_lowercase) {
        texto.push(' ');
    } else {
        let primeira: String = linha.chars().take_while(|c| c.is_alphabetic()).collect();
        if texto.ends_with('\u{ad}') || !PRONOMES.contains(&primeira.as_str()) {
            texto.pop();
        }
    }
    texto.push_str(linha);
}

fn acaba_frase(t: &str) -> bool {
    t.trim_end_matches(['”', '"', '’', '\'', ')', ']', '»'])
        .ends_with(['.', '!', '?', ':', ';'])
}

/// Um trecho do documento: um parágrafo ou um título.
#[derive(Debug, PartialEq)]
struct Trecho {
    texto: String,
    /// 0 para parágrafo, 1 ou 2 para título.
    titulo: u8,
}

/// `nativa`: o texto nasceu no computador, e o tamanho das letras diz o que é título. No OCR ele varia demais.
fn trechos(l: &[Linha], corpo: f32, nativa: bool) -> Vec<Trecho> {
    let mut saida: Vec<Trecho> = vec![];
    // As linhas cheias dão as margens do texto.
    let passo = mediana(
        l.windows(2)
            .map(|p| p[1].y[0] - p[0].y[0])
            .filter(|d| *d > 0.0 && *d < 4.0 * corpo),
    );
    let grau = |l: &Linha| match l.alto() / corpo.max(0.001) {
        _ if !nativa || l.texto.chars().count() > 160 => 0,
        r if r >= 1.6 => 1,
        r if r >= 1.22 => 2,
        _ => 0,
    };
    for (i, linha) in l.iter().enumerate() {
        let titulo = grau(linha);
        let segue = i > 0 && {
            let antes = &l[i - 1];
            let (desce, salto) = (linha.y[0] > antes.y[0], linha.y[0] - antes.y[0]);
            let direita = l[i.saturating_sub(6)..(i + 6).min(l.len())]
                .iter()
                .map(|l| l.x[1])
                .fold(0.0, f32::max);
            let curta = antes.x[1] < direita - 0.12 && acaba_frase(&antes.texto);
            let recuo = linha.x[0] - antes.x[0];
            let entrou = recuo > corpo * 0.8 && recuo < 0.3 && acaba_frase(&antes.texto);
            let outra_coluna = !desce && acaba_frase(&antes.texto);
            titulo == grau(antes)
                && !curta
                && !entrou
                && !outra_coluna
                && (!desce || salto < passo.max(corpo) * if titulo > 0 { 2.2 } else { 1.55 })
        };
        match saida.last_mut() {
            Some(t) if segue => juntar(&mut t.texto, &linha.texto),
            _ => saida.push(Trecho {
                texto: linha.texto.clone(),
                titulo,
            }),
        }
    }
    saida
}

/// Impede que um sinal do texto vire formatação. Mexe no mínimo, para o texto continuar agradável de ler sem programa.
fn proteger(t: &str) -> String {
    let mut s = String::with_capacity(t.len() + 8);
    let letras: Vec<char> = t.chars().collect();
    for (i, &c) in letras.iter().enumerate() {
        let vizinha = |k: Option<usize>| k.and_then(|k| letras.get(k)).copied().unwrap_or(' ');
        let (antes, depois) = (vizinha(i.checked_sub(1)), vizinha(Some(i + 1)));
        let muda = match c {
            '\\' | '`' => true,
            '*' => !(antes.is_whitespace() && depois.is_whitespace()),
            '_' => !(antes.is_alphanumeric() && depois.is_alphanumeric()),
            '<' => depois.is_ascii_alphabetic() || matches!(depois, '/' | '!' | '?'),
            '(' => antes == ']',
            '&' => depois == '#' || depois.is_ascii_alphabetic() && t.contains(';'),
            _ => false,
        };
        if muda {
            s.push('\\');
        }
        s.push(c);
    }
    // No começo do parágrafo, "1." viraria lista e seria renumerado, e "#" viraria título.
    let numero = s.chars().take_while(char::is_ascii_digit).count();
    let depois = s[numero..].chars().next();
    if (1..=9).contains(&numero) && matches!(depois, Some('.' | ')')) {
        s.insert(numero, '\\');
    } else if s.starts_with(['#', '>', '+', '=', '|', '~'])
        || s.starts_with("- ")
        || s.starts_with("* ")
        || s.starts_with("--")
        || (s.starts_with('[') && s.contains("]:"))
    {
        s.insert(0, '\\');
    }
    s
}

fn exportar(
    original: &Path,
    senha: Option<&str>,
    temporarios: &Path,
    parar: &AtomicBool,
    avisar: &dyn Fn(i32, i32),
) -> Resultado<Exportado> {
    const LOTE: i32 = 8;
    let doc = Documento::abrir(original, senha)?;
    let paginas = doc.paginas();
    let mut e = Exportado {
        paginas,
        ..Exportado::default()
    };
    let mut lidas: Vec<(Vec<Linha>, bool)> = vec![];
    for de in (0..paginas).step_by(LOTE as usize) {
        if parar.load(Ordering::Relaxed) {
            return erro("cancelado", "Cancelado. Não criei o arquivo.");
        }
        let ate = (de + LOTE).min(paginas);
        for (n, (proporcao, palavras)) in (de..).zip(textos(original, senha, de..ate)?) {
            if palavras.is_empty() {
                e.sem_texto.push(n + 1);
            }
            let nativa = doc.situacao(n).is_ok_and(|s| s == Situacao::Digital);
            lidas.push((linhas(proporcao, &palavras), nativa));
        }
        avisar(ate, paginas);
    }
    if e.sem_texto.len() == lidas.len() {
        return Ok(e);
    }
    // O tamanho de letra mais comum no documento, contado por letra e não por linha.
    let comum = |so: bool| {
        let l = lidas.iter().filter(|l| l.1 == so).flat_map(|l| &l.0);
        mediana(l.flat_map(|l| std::iter::repeat_n(l.alto(), l.texto.len().div_ceil(20))))
    };
    let corpos = [comum(false), comum(true)];
    let mut md = String::new();
    // O parágrafo que terminou sem ponto no pé da página anterior.
    let mut aberto = false;
    for (n, (l, nativa)) in lidas.iter().enumerate() {
        let marca = format!("*[página {}]*", n + 1);
        let vazia = l.is_empty();
        let trechos = trechos(l, corpos[usize::from(*nativa)], *nativa);
        let continua = aberto
            && trechos
                .first()
                .is_some_and(|t| t.titulo == 0 && t.texto.starts_with(char::is_lowercase));
        if continua {
            // A marca entra no meio da frase, no ponto exato em que a página vira.
            let fim = md.trim_end().len();
            md.truncate(fim);
            md += &format!(" {marca} ");
        } else {
            md += &format!("{marca}{}\n\n", if vazia { " (sem texto)" } else { "" });
        }
        for t in &trechos {
            md += ["", "# ", "## "][usize::from(t.titulo)];
            md += &proteger(&t.texto);
            md += "\n\n";
        }
        aberto = trechos
            .last()
            .is_some_and(|t| t.titulo == 0 && !acaba_frase(&t.texto));
    }
    fs::create_dir_all(temporarios)?;
    let provisorio = Provisorio::em(temporarios, "texto");
    fs::write(&provisorio.0, md.trim_end().to_owned() + "\n")?;
    let (caminho, cortou) = entregar(&provisorio.0, original, "", "md")?;
    e.nome = caminho
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    e.nome_encurtado = cortou;
    Ok(e)
}

/// O andamento chega à tela pelo aviso "exportar": páginas prontas e total.
#[tauri::command(async)]
pub fn exportar_md(app: AppHandle, estado: State<Estado>, id: u32) -> Resultado<Exportado> {
    let (c, s) = estado.caminho(id)?;
    let _tarefa = estado.ocupar(&c)?;
    let avisar = |prontas: i32, total: i32| {
        let _ = app.emit("exportar", (prontas, total));
    };
    exportar(
        &c,
        s.as_deref(),
        &estado.temporarios(),
        estado.parar(),
        &avisar,
    )
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::{pdf, Pasta};

    fn linha(t: &str, x0: f32, x1: f32, y: f32) -> Linha {
        Linha {
            texto: t.into(),
            x: [x0, x1],
            y: [y, y + 0.02],
        }
    }

    #[test]
    fn linhas_voltam_a_ser_paragrafos() {
        let l = [
            linha("DA POSSE", 0.4, 0.6, 0.05),
            linha("A posse é o exercício de fato da pro-", 0.15, 0.9, 0.12),
            linha("priedade. Ela pode tornar-", 0.1, 0.9, 0.15),
            linha("se justa ou injusta.", 0.1, 0.4, 0.18),
            linha("Outro parágrafo começa aqui e segue até", 0.15, 0.9, 0.21),
            linha("o fim da página.", 0.1, 0.3, 0.24),
        ];
        let t: Vec<String> = trechos(&l, 0.02, true)
            .into_iter()
            .map(|t| t.texto)
            .collect();
        assert_eq!(
            t,
            [
                "DA POSSE",
                "A posse é o exercício de fato da propriedade. Ela pode tornar-se justa ou injusta.",
                "Outro parágrafo começa aqui e segue até o fim da página."
            ]
        );
    }

    #[test]
    fn sinais_do_texto_nao_viram_formatacao() {
        for (de, para) in [
            ("1. Dos fatos", "1\\. Dos fatos"),
            ("Art. 1.196. Considera-se", "Art. 1.196. Considera-se"),
            ("* nota", "\\* nota"),
            ("5 * 3", "5 * 3"),
            ("nome_do_arquivo e _isto_", "nome_do_arquivo e \\_isto\\_"),
            ("# 7", "\\# 7"),
            ("- 12 -", "\\- 12 -"),
            ("2024", "2024"),
            ("[1](2)", "[1]\\(2)"),
            ("a < b e <b>", "a < b e \\<b>"),
        ] {
            assert_eq!(proteger(de), para);
        }
    }

    #[test]
    fn grava_ao_lado_sem_substituir_e_diz_o_que_falta() {
        let p = Pasta::nova("md");
        let t = p.0.join("Temporários");
        fs::write(
            p.0.join("Tese.pdf"),
            pdf(&["Primeira pagina", "", "Fim."], "", ""),
        )
        .unwrap();
        fs::write(p.0.join("Vazio.pdf"), pdf(&["", ""], "", "")).unwrap();
        p.arquivo("Tese.md", "já existia");
        let nunca = AtomicBool::new(false);
        let e = exportar(&p.0.join("Tese.pdf"), None, &t, &nunca, &|_, _| {}).unwrap();
        assert_eq!(
            (e.nome.as_deref(), &e.sem_texto[..]),
            (Some("Tese (2).md"), &[2][..])
        );
        assert_eq!(p.le("Tese.md"), "já existia");
        assert_eq!(
            p.le("Tese (2).md"),
            "*[página 1]*\n\nPrimeira pagina\n\n*[página 2]* (sem texto)\n\n*[página 3]*\n\nFim.\n"
        );
        let e = exportar(&p.0.join("Vazio.pdf"), None, &t, &nunca, &|_, _| {}).unwrap();
        assert!(e.nome.is_none() && e.sem_texto == [1, 2]);
        assert_eq!(fs::read_dir(&t).unwrap().count(), 0);
    }

    /// Para conferências à mão: RATO_PDFS="a.pdf:b.pdf" cargo test a_mao_md -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_mao_md() {
        let t = std::env::temp_dir().join("rato-md");
        for c in std::env::var("RATO_PDFS").unwrap().split(':') {
            let comeco = std::time::Instant::now();
            let r = exportar(Path::new(c), None, &t, &AtomicBool::new(false), &|_, _| {});
            println!("{c}\n  {:?} {r:?}", comeco.elapsed());
        }
    }
}
