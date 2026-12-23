//! Página difícil (foto de documento, fundo estampado, letra apagada): o leitor passa várias vezes, com preparos
//! diferentes da imagem, e aqui se fica, em cada lugar da página, com a palavra lida com mais segurança.

use crate::leitor::{duvidosa, Palavra};

/// Abaixo desta certeza, de 0 a 100, a palavra é mais provavelmente mancha do que letra.
const CERTEZA: f32 = 60.0;

/// A partir daqui, o leitor principal quase nunca erra.
pub const SEGURA: f32 = 90.0;

/// Marca da palavra que não pode mudar.
const GUARDADA: f32 = 1000.0;

/// Quanto sobe a certeza de uma palavra a cada outro leitor que leu o mesmo, no mesmo lugar.
const ACORDO: f32 = 30.0;

/// Acima de tantas linhas (planta, tabela enorme), comparar todas com todas demora.
const MUITAS: usize = 400;

struct Achada {
    p: Palavra,
    /// Caixa em pé que envolve a palavra: esquerda, topo, direita e base.
    caixa: [f32; 4],
    /// Lugar na ordem de leitura da primeira passada, quando ela viu algo ali.
    ordem: Option<usize>,
}

fn direcao(p: &Palavra) -> [f32; 2] {
    let (x, y) = (p.ate[0] - p.de[0], p.ate[1] - p.de[1]);
    let t = x.hypot(y).max(1.0);
    [x / t, y / t]
}

fn caixa(p: &Palavra) -> [f32; 4] {
    let d = direcao(p);
    // Das letras para cima, na direção da leitura.
    let (cx, cy) = (d[1] * p.alto, -d[0] * p.alto);
    let (x, y) = (
        [p.de[0], p.ate[0], p.de[0] + cx, p.ate[0] + cx],
        [p.de[1], p.ate[1], p.de[1] + cy, p.ate[1] + cy],
    );
    let menor = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
    let maior = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
    [menor(x), menor(y), maior(x), maior(y)]
}

fn no_mesmo_lugar(a: &[f32; 4], b: &[f32; 4]) -> bool {
    let (l, h) = (
        a[2].min(b[2]) - a[0].max(b[0]),
        a[3].min(b[3]) - a[1].max(b[1]),
    );
    let area = |c: &[f32; 4]| (c[2] - c[0]) * (c[3] - c[1]);
    l > 0.0 && h > 0.0 && l * h > 0.25 * area(a).min(area(b))
}

/// A palavra vale? Pedaço de uma ou duas letras costuma ser sujeira, e por isso precisa de mais certeza.
fn vale(p: &Palavra) -> bool {
    if p.certeza >= GUARDADA {
        return true; // até um travessão ou um "&" solto
    }
    let letras = p
        .texto
        .chars()
        .filter(|&c| c.is_alphanumeric() || c == '§')
        .count();
    letras > 0 && p.certeza >= if letras < 3 { CERTEZA + 15.0 } else { CERTEZA }
}

/// Maiúscula no meio da palavra, depois de minúscula: "UniversiDaDE". Quase sempre é versalete, isto é, texto todo em
/// maiúsculas em que a primeira é maior, e que o leitor confunde com minúsculas.
pub fn versalete(t: &str) -> bool {
    let mut antes = ' ';
    t.chars().filter(|c| c.is_alphabetic()).count() > 3
        && t.chars().any(|c| {
            let virou = antes.is_lowercase() && c.is_uppercase();
            antes = c;
            virou
        })
}

fn em_maiusculas(t: &str) -> bool {
    t.chars().filter(|c| c.is_uppercase()).count() > 1 && !t.contains(char::is_lowercase)
}

/// Um sinal só, repetido: "00000". Costuma ser moldura, pontilhado ou enfeite.
fn enfeite(t: &str) -> bool {
    let mut c = t.chars();
    let primeiro = c.next();
    t.chars().count() > 3 && c.all(|x| Some(x) == primeiro)
}

fn sem_acento(t: &str) -> String {
    t.chars()
        .map(|c| {
            let m = match c.to_lowercase().next().unwrap_or(c) {
                'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                _ => return c,
            };
            if c.is_uppercase() {
                m.to_ascii_uppercase()
            } else {
                m
            }
        })
        .collect()
}

fn acentos(t: &str) -> usize {
    let limpo = sem_acento(t);
    t.chars().zip(limpo.chars()).filter(|(a, b)| a != b).count()
}

/// A palavra sem os sinais das pontas. Ponto ou vírgula no fim não contam na hora de comparar.
fn miolo(t: &str) -> &str {
    t.trim_matches(|c: char| !c.is_alphanumeric())
}

/// Junta o que leram leitores diferentes, nesta ordem: o principal, a lupa e o do sistema, que pode vir vazio.
/// Cada um erra num lugar, e quando dois concordam é bom sinal. Com `guardar`, o que o principal leu bem não muda.
pub fn fundir_leitores(mut passadas: Vec<Vec<Palavra>>, guardar: bool) -> Vec<Palavra> {
    let caixas: Vec<Vec<[f32; 4]>> = passadas
        .iter()
        .map(|v| v.iter().map(caixa).collect())
        .collect();
    // O que os outros leitores puseram no mesmo lugar desta palavra.
    let vizinhas = |n: usize, i: usize| {
        let c = caixas[n][i];
        let caixas = &caixas;
        (0..caixas.len())
            .filter(move |&m| m != n)
            .flat_map(move |m| (0..caixas[m].len()).map(move |j| (m, j)))
            .filter(move |&(m, j)| no_mesmo_lugar(&c, &caixas[m][j]))
    };
    let mut boas = vec![];
    if guardar {
        for p in passadas[1..].iter_mut().flatten() {
            if enfeite(&p.texto) {
                p.certeza = 0.0;
            }
        }
        for linha in passadas[0].split_inclusive(|p| p.fim_da_linha) {
            let ruim = duvidosa(linha);
            boas.extend(linha.iter().map(|p| !ruim && p.certeza >= SEGURA));
        }
    }
    // Mesmo seguro, o principal perde quando os outros dois leram a mesma coisa e não é questão de acento ou de sinal.
    for i in (0..boas.len()).filter(|&i| boas[i]).collect::<Vec<_>>() {
        let letras = |t: &str| sem_acento(miolo(t)).replace('°', "º");
        let meu = letras(&passadas[0][i].texto);
        let lido = |m: usize| {
            let v = vizinhas(0, i).filter(move |o| o.0 == m);
            v.map(|(m, j)| letras(&passadas[m][j].texto))
                .collect::<Vec<_>>()
        };
        let (a, b) = (lido(1), lido(2));
        boas[i] = !(a.len() == 1 && a == b && a[0] != meu && a[0].len() > 2);
    }
    // Linhas com versalete: onde alguém leu a palavra toda em maiúsculas, deve ter razão.
    let lidas_assim: Vec<Vec<bool>> = passadas
        .iter()
        .map(|v| v.iter().map(|p| em_maiusculas(&p.texto)).collect())
        .collect();
    let mut maiusculas = vec![];
    for (n, v) in passadas.iter_mut().enumerate() {
        let mut i = 0;
        for linha in v.split_inclusive_mut(|p| p.fim_da_linha) {
            let mut achou = false;
            for p in linha.iter_mut().filter(|p| versalete(&p.texto)) {
                if p.texto.starts_with(char::is_uppercase) && (n > 0 || p.certeza < SEGURA) {
                    achou = true;
                    if p.certeza < SEGURA {
                        p.texto = p.texto.to_uppercase();
                    }
                }
            }
            // Título todo em versalete: nenhuma palavra começa com minúscula.
            if achou
                && !linha
                    .iter()
                    .any(|p| p.texto.starts_with(char::is_lowercase))
            {
                for (k, p) in linha.iter_mut().enumerate() {
                    if n > 0 || boas.get(i + k) != Some(&true) {
                        p.texto = p.texto.to_uppercase();
                    }
                }
            }
            if achou {
                maiusculas.extend(
                    (i..i + linha.len()).flat_map(|i| vizinhas(n, i).map(move |o| (n, i, o))),
                );
            }
            i += linha.len();
        }
    }
    maiusculas.retain(|&(_, _, (m, j))| lidas_assim[m][j]);
    for &(n, i, (m, j)) in &maiusculas {
        if passadas[n][i].texto.to_uppercase() == passadas[m][j].texto {
            passadas[n][i].texto = passadas[m][j].texto.clone();
        }
    }
    // Os outros dois não distinguem o "º" de ordem do "°" de grau. O principal distingue.
    let mut trocas = vec![];
    let mut soma: Vec<Vec<f32>> = passadas.iter().map(|v| vec![0.0; v.len()]).collect();
    for (n, v) in passadas.iter().enumerate() {
        for (i, p) in v.iter().enumerate() {
            let mut quem = [false; 3];
            for (m, j) in vizinhas(n, i) {
                let o = &passadas[m][j].texto;
                quem[m] |= !miolo(o).is_empty() && miolo(o) == miolo(&p.texto);
                let so_o_grau = n > 0 && m == 0 && p.texto.contains('°');
                // Em maiúsculas, o leitor do sistema é quem menos perde acento. Em minúsculas, toma mancha por acento.
                let so_o_acento = n < 2
                    && m == 2
                    && em_maiusculas(o)
                    && sem_acento(o) == sem_acento(&p.texto)
                    && acentos(o) > acentos(&p.texto);
                if so_o_acento || so_o_grau && *o == p.texto.replace('°', "º") {
                    trocas.push((n, i, o.clone()));
                }
            }
            if versalete(&p.texto) && (n > 0 || p.certeza < SEGURA) {
                soma[n][i] -= ACORDO;
            }
            soma[n][i] += ACORDO * quem.iter().filter(|q| **q).count() as f32;
        }
    }
    // Os que misturaram as letras costumam errar juntos. Quem não misturou vale mais do que os dois.
    maiusculas.sort_unstable_by_key(|m| m.2);
    maiusculas.dedup_by_key(|m| m.2);
    for &(_, _, (m, j)) in &maiusculas {
        soma[m][j] += 2.0 * ACORDO;
    }
    for (n, i, t) in trocas {
        if n > 0 || boas.get(i) != Some(&true) {
            passadas[n][i].texto = t;
        }
    }
    for (p, s) in passadas.iter_mut().flatten().zip(soma.iter().flatten()) {
        p.certeza += s;
    }
    for (p, _) in passadas[0].iter_mut().zip(boas).filter(|(_, b)| *b) {
        p.certeza = GUARDADA;
    }
    fundir(passadas)
}

/// Tudo o que um leitor só leu, sem descartar nada, posto na ordem de leitura pela posição na página.
pub fn so_um(mut palavras: Vec<Palavra>) -> Vec<Palavra> {
    for p in &mut palavras {
        p.certeza += GUARDADA;
    }
    let mut todas = fundir(vec![vec![], palavras]);
    for p in &mut todas {
        p.certeza -= GUARDADA;
    }
    todas
}

/// Junta as passadas. A primeira dá a ordem de leitura.
pub fn fundir(passadas: Vec<Vec<Palavra>>) -> Vec<Palavra> {
    let mut todas: Vec<Achada> = passadas
        .into_iter()
        .enumerate()
        .flat_map(|(n, v)| {
            v.into_iter().enumerate().map(move |(i, p)| Achada {
                caixa: caixa(&p),
                ordem: (n == 0).then_some(i),
                p,
            })
        })
        .collect();
    // Na dúvida entre duas leituras do mesmo lugar, a mais longa costuma ser a palavra inteira.
    let peso = |a: &Achada| {
        a.p.certeza + 1.5 * a.p.texto.chars().count().min(8) as f32
            - if vale(&a.p) { 0.0 } else { 200.0 }
    };
    todas.sort_by(|a, b| peso(b).total_cmp(&peso(a)));
    let mut ficam: Vec<Achada> = vec![];
    for a in todas {
        match ficam
            .iter_mut()
            .find(|f| no_mesmo_lugar(&f.caixa, &a.caixa))
        {
            Some(f) => f.ordem = [f.ordem, a.ordem].into_iter().flatten().min(),
            None if vale(&a.p) => ficam.push(a),
            None => {}
        }
    }
    em_linhas(ficam)
}

/// Refaz as linhas: palavras seguidas, na mesma direção e na mesma altura.
fn em_linhas(mut soltas: Vec<Achada>) -> Vec<Palavra> {
    let ao_longo = |a: &Achada, d: [f32; 2]| a.p.de[0] * d[0] + a.p.de[1] * d[1];
    let fim = |a: &Achada, d: [f32; 2]| a.p.ate[0] * d[0] + a.p.ate[1] * d[1];
    let atraves = |a: &Achada, d: [f32; 2]| a.p.de[1] * d[0] - a.p.de[0] * d[1];
    soltas.sort_by(|a, b| ao_longo(a, direcao(&a.p)).total_cmp(&ao_longo(b, direcao(&b.p))));
    let mut linhas: Vec<Vec<Achada>> = vec![];
    for a in soltas {
        let (d, h) = (direcao(&a.p), a.p.alto);
        let cabe = |l: &Vec<Achada>| {
            let u = &l[l.len() - 1];
            let (e, g) = (direcao(&u.p), u.p.alto);
            let vao = ao_longo(&a, e) - fim(u, e);
            d[0] * e[0] + d[1] * e[1] > 0.98
                && (atraves(&a, e) - atraves(u, e)).abs() < 0.45 * h.min(g)
                && (0.5..2.0).contains(&(h / g))
                && vao < 2.0 * h.max(g)
                && vao > -h.max(g)
        };
        match linhas.iter_mut().find(|l| cabe(l)) {
            Some(l) => l.push(a),
            None => linhas.push(vec![a]),
        }
    }
    // Linha que a primeira passada não viu entra logo depois da que está acima dela.
    let caixas: Vec<([f32; 4], Option<usize>)> = linhas
        .iter()
        .map(|l| {
            let c = l
                .iter()
                .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |c, a| {
                    let k = a.caixa;
                    [
                        c[0].min(k[0]),
                        c[1].min(k[1]),
                        c[2].max(k[2]),
                        c[3].max(k[3]),
                    ]
                });
            (c, l.iter().filter_map(|a| a.ordem).min())
        })
        .collect();
    let vistas = caixas.iter().filter(|c| c.1.is_some()).count();
    // Se a primeira passada viu pouco, a ordem dela não serve de guia.
    let fila = if vistas * 3 < caixas.len() * 2 && caixas.len() <= MUITAS {
        ordem_na_pagina(&caixas.iter().map(|c| c.0).collect::<Vec<_>>())
    } else {
        ordem_da_primeira(&caixas)
    };
    let mut linhas: Vec<_> = linhas.into_iter().map(Some).collect();
    let mut saida = vec![];
    for i in fila {
        let mut l: Vec<Palavra> = linhas[i]
            .take()
            .into_iter()
            .flatten()
            .map(|a| a.p)
            .collect();
        alinhar(&mut l);
        saida.append(&mut l);
    }
    saida
}

/// Na ordem da primeira passada, com cada linha que ela não viu logo depois da que está acima.
fn ordem_da_primeira(caixas: &[([f32; 4], Option<usize>)]) -> Vec<usize> {
    let chave = |i: usize| {
        let (c, ordem) = caixas[i];
        if let Some(o) = ordem {
            return (o as f32, 0.0, c[0]);
        }
        let acima = caixas
            .iter()
            .filter(|(k, o)| o.is_some() && k[1] < c[1] && k[0] < c[2] && c[0] < k[2])
            .max_by(|a, b| a.0[1].total_cmp(&b.0[1]));
        let depois = acima.and_then(|a| a.1).map_or(-0.5, |o| o as f32 + 0.5);
        (depois, c[1], c[0])
    };
    let mut fila: Vec<_> = (0..caixas.len()).map(|i| (chave(i), i)).collect();
    fila.sort_by(|(a, _), (b, _)| {
        a.0.total_cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
    });
    fila.into_iter().map(|(_, i)| i).collect()
}

/// Pela posição, coluna por coluna. Uma linha vem antes da que está abaixo dela, e a coluna da esquerda vem antes da
/// que está à direita, a menos que entre as duas haja uma linha que atravesse ambas, como um título.
fn ordem_na_pagina(c: &[[f32; 4]]) -> Vec<usize> {
    let meio = |i: usize| (c[i][1] + c[i][3]) / 2.0;
    let folga = |i: usize, j: usize| 0.3 * (c[i][3] - c[i][1]).min(c[j][3] - c[j][1]);
    let juntas = |i: usize, j: usize| c[i][0].max(c[j][0]) + folga(i, j) < c[i][2].min(c[j][2]);
    let antes = |i: usize, j: usize| {
        if juntas(i, j) {
            return meio(i) < meio(j);
        }
        let (alto, baixo) = (meio(i).min(meio(j)), meio(i).max(meio(j)));
        c[i][0] < c[j][0]
            && !(0..c.len())
                .any(|k| meio(k) > alto && meio(k) < baixo && juntas(k, i) && juntas(k, j))
    };
    let n = c.len();
    let mut de_cima: Vec<usize> = (0..n).collect();
    de_cima.sort_by(|&a, &b| {
        meio(a)
            .total_cmp(&meio(b))
            .then(c[a][0].total_cmp(&c[b][0]))
    });
    // Quem vem antes de cada linha. Sai primeiro quem não espera ninguém; num impasse, a mais alta.
    let mut espera: Vec<usize> = (0..n)
        .map(|j| (0..n).filter(|&i| i != j && antes(i, j)).count())
        .collect();
    let (mut fila, mut saiu) = (Vec::with_capacity(n), vec![false; n]);
    while fila.len() < n {
        let livres = || de_cima.iter().copied().filter(|&i| !saiu[i]);
        let i = livres().find(|&i| espera[i] == 0).or(livres().next());
        let Some(i) = i else { break };
        saiu[i] = true;
        fila.push(i);
        for j in (0..n).filter(|&j| !saiu[j] && antes(i, j)) {
            espera[j] -= 1;
        }
    }
    fila
}

/// Os leitores às vezes entregam palavras encostadas, e há programa que só vê espaço quando existe um vão entre elas.
/// Aqui toda palavra se afasta um pouco da seguinte, se for preciso.
pub fn separar(palavras: &mut [Palavra]) {
    for linha in palavras.split_inclusive_mut(|p| p.fim_da_linha) {
        for i in 1..linha.len() {
            let (antes, depois) = linha.split_at_mut(i);
            let (a, b) = (&mut antes[i - 1], &mut depois[0]);
            let (d, e, alto) = (direcao(a), direcao(b), a.alto.min(b.alto));
            let ha = (b.de[0] - a.ate[0]) * d[0] + (b.de[1] - a.ate[1]) * d[1];
            // Muito uma por cima da outra não é falta de vão: é outra coisa, e fica como está.
            if d[0] * e[0] + d[1] * e[1] < 0.98 || !(-alto..0.28 * alto).contains(&ha) {
                continue;
            }
            // Palavra de uma letra encolhe, mas não some.
            let recua = |p: &Palavra| {
                let largura = (p.ate[0] - p.de[0]).hypot(p.ate[1] - p.de[1]);
                ((0.28 * alto - ha) / 2.0).min(largura / 3.0)
            };
            let (ra, rb) = (recua(a), recua(b));
            a.ate = [a.ate[0] - d[0] * ra, a.ate[1] - d[1] * ra];
            b.de = [b.de[0] + e[0] * rb, b.de[1] + e[1] * rb];
        }
    }
}

/// Cada passada tem a sua linha de base. Aqui todas as palavras da linha passam a se apoiar na mesma.
fn alinhar(l: &mut [Palavra]) {
    let (a, b) = (l[0].de, l[l.len() - 1].ate);
    let t = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.0);
    let d = [(b[0] - a[0]) / t, (b[1] - a[1]) / t];
    for p in l.iter_mut() {
        p.fim_da_linha = false;
        for q in [&mut p.de, &mut p.ate] {
            let k = (q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1];
            *q = [a[0] + k * d[0], a[1] + k * d[1]];
        }
    }
    mesma_altura(l);
    l[l.len() - 1].fim_da_linha = true;
}

/// Na mesma linha, todas com a mesma altura: a maior que não seja um traço ou mancha.
pub fn mesma_altura(l: &mut [Palavra]) {
    let mut a: Vec<f32> = l.iter().map(|p| p.alto).collect();
    a.sort_by(f32::total_cmp);
    let teto = a[a.len() / 2] * 1.5;
    let alto = a
        .iter()
        .rev()
        .find(|&&v| v <= teto)
        .copied()
        .unwrap_or(teto);
    l.iter_mut().for_each(|p| p.alto = alto);
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn palavras_encostadas_ganham_um_vao() {
        let p = |texto: &str, a: f32, b: f32, deitada: bool| Palavra {
            texto: texto.into(),
            fim_da_linha: texto == "queijo",
            de: if deitada { [50.0, a] } else { [a, 50.0] },
            ate: if deitada { [50.0, b] } else { [b, 50.0] },
            alto: 25.0,
            certeza: 90.0,
        };
        for deitada in [false, true] {
            let mut v = vec![
                p("Não", 0.0, 60.0, deitada),
                p("é", 60.0, 81.0, deitada),
                p("queijo", 100.0, 200.0, deitada),
                p("rato", 0.0, 50.0, deitada),
            ];
            separar(&mut v);
            let eixo = deitada as usize;
            let lados: Vec<_> = v.iter().map(|p| (p.de[eixo], p.ate[eixo])).collect();
            // Só as duas encostadas se afastam. O vão largo e a outra linha ficam como estavam.
            let certo = [(0.0, 56.5), (63.5, 81.0), (100.0, 200.0), (0.0, 50.0)];
            for (l, c) in lados.iter().zip(certo) {
                assert!(
                    (l.0 - c.0).abs() < 0.01 && (l.1 - c.1).abs() < 0.01,
                    "{lados:?}"
                );
            }
        }
    }

    fn p(texto: &str, x: f32, y: f32, certeza: f32) -> Palavra {
        Palavra {
            texto: texto.into(),
            fim_da_linha: false,
            de: [x, y],
            ate: [x + 20.0 * texto.chars().count() as f32, y],
            alto: 30.0,
            certeza,
        }
    }

    fn frase(v: &[Palavra]) -> String {
        v.iter()
            .map(|p| p.texto.clone() + if p.fim_da_linha { "|" } else { " " })
            .collect()
    }

    #[test]
    fn fica_a_leitura_mais_segura_de_cada_lugar() {
        let r = fundir(vec![
            vec![
                p("ESTADO", 100.0, 100.0, 95.0),
                p("D0", 240.0, 100.0, 40.0),
                p("BIO", 100.0, 200.0, 62.0),
            ],
            vec![
                p("DO", 240.0, 102.0, 93.0),
                p("RIO", 100.0, 201.0, 91.0),
                p("CIVIL", 180.0, 199.0, 88.0),
            ],
        ]);
        assert_eq!(frase(&r), "ESTADO DO|RIO CIVIL|");
        assert!(r[1].de[1] - r[0].de[1] < 2.1 && r[0].alto == r[1].alto);
    }

    #[test]
    fn dois_leitores_de_acordo_vencem_um_seguro() {
        let v = vec![
            vec![p("RIO", 100.0, 100.0, 60.0)],
            vec![p("R10", 100.0, 100.0, 85.0), p("7", 400.0, 100.0, 50.0)],
            vec![p("RIO.", 100.0, 101.0, 62.0), p("9", 400.0, 100.0, 50.0)],
        ];
        assert_eq!(frase(&fundir(v.clone())), "R10|");
        assert_eq!(frase(&fundir_leitores(v, false)), "RIO.|");
    }

    #[test]
    fn titulo_em_versalete() {
        assert!(versalete("UniversiDaDE") && versalete("PONTIFíCIa"));
        assert!(![
            "Janeiro",
            "DIREITO",
            "outorga-lhe",
            "DIC-RJ",
            "PhD",
            "Sant'Ana"
        ]
        .iter()
        .any(|t| versalete(t)));
        // O leitor principal e a lupa misturam as letras; o do sistema leu certo.
        let principal = vec![
            p("UniversiDaDE", 100.0, 100.0, 74.0),
            p("Carócica", 365.0, 100.0, 12.0),
            p("Rerror", 550.0, 100.0, 88.0),
            p("Rio", 690.0, 100.0, 97.0),
        ];
        let lupa = vec![
            p("UniverSIdade", 100.0, 100.0, 70.0),
            p("CAtÓLIca", 365.0, 100.0, 62.0),
            p("RErrOR", 550.0, 100.0, 92.0),
            p("Rio", 690.0, 100.0, 90.0),
        ];
        let sistema = vec![
            p("UNIVERSIDADE", 100.0, 100.0, 80.0),
            p("CATÓLICA", 365.0, 100.0, 80.0),
            p("REITOR", 550.0, 100.0, 80.0),
            p("RIO", 690.0, 100.0, 80.0),
        ];
        let tres = vec![principal.clone(), lupa.clone(), sistema];
        assert_eq!(
            frase(&fundir_leitores(tres, true)),
            "UNIVERSIDADE CATÓLICA REITOR RIO|"
        );
        let dois = frase(&fundir_leitores(vec![principal, lupa, vec![]], true));
        assert_eq!(dois, "UNIVERSIDADE CATÓLICA RERROR RIO|");
    }

    #[test]
    fn em_pagina_boa_o_que_foi_bem_lido_nao_muda() {
        let mut fim = p("OBRIGAÇAO", 400.0, 100.0, 80.0);
        fim.fim_da_linha = true;
        let com = |mut v: Vec<Palavra>, t: &str, certeza: f32| {
            v.push(p(t, 100.0, 300.0, certeza));
            v
        };
        let r = fundir_leitores(
            vec![
                vec![
                    p("nº", 100.0, 100.0, 93.0),
                    p("1º,", 200.0, 100.0, 75.0),
                    fim,
                ],
                vec![
                    p("no", 100.0, 100.0, 100.0),
                    p("1°,", 200.0, 100.0, 95.0),
                    p("OBRIGAÇAO", 400.0, 100.0, 90.0),
                    p("000000", 100.0, 900.0, 90.0),
                ],
                vec![
                    p("no", 100.0, 100.0, 80.0),
                    p("1°,", 200.0, 100.0, 80.0),
                    p("OBRIGAÇÃO", 400.0, 100.0, 80.0),
                ],
            ],
            true,
        );
        assert_eq!(frase(&r), "nº|1º,|OBRIGAÇÃO|");
        // Sinal solto e parágrafo ficam.
        let v = vec![
            vec![p("–", 100.0, 100.0, 95.0), p("$", 300.0, 100.0, 72.0)],
            vec![p("§", 300.0, 100.0, 100.0)],
            vec![],
        ];
        assert_eq!(frase(&fundir_leitores(v, true)), "–|§|");
        // Dois contra um: "Clvil" cai, mesmo lido com segurança. Um contra um, fica.
        let tres = |b: &str| {
            let v = |t: &str, c: f32| com(vec![], t, c);
            fundir_leitores(vec![v("Clvil", 91.0), v("Civil", 100.0), v(b, 80.0)], true)
        };
        assert_eq!(frase(&tres("Civil")), "Civil|");
        assert_eq!(frase(&tres("Cvil")), "Clvil|");
    }

    #[test]
    fn sujeira_sai_e_linha_nova_entra_no_lugar_certo() {
        let r = fundir(vec![
            vec![
                p("Primeira", 100.0, 100.0, 90.0),
                p("Terceira", 100.0, 300.0, 90.0),
                p("ur", 600.0, 300.0, 65.0),
                p("=", 600.0, 100.0, 99.0),
            ],
            vec![
                p("Segunda", 100.0, 200.0, 85.0),
                p("Alto", 100.0, 20.0, 85.0),
                p("mancha", 100.0, 400.0, 30.0),
            ],
        ]);
        assert_eq!(frase(&r), "Alto|Primeira|Segunda|Terceira|");
    }

    #[test]
    fn colunas_seguem_a_ordem_da_primeira_passada() {
        let r = fundir(vec![
            vec![
                p("um", 100.0, 100.0, 90.0),
                p("dois", 100.0, 200.0, 50.0),
                p("tres", 900.0, 100.0, 90.0),
                p("quatro", 900.0, 200.0, 90.0),
            ],
            vec![p("dois", 100.0, 200.0, 90.0)],
        ]);
        assert_eq!(frase(&r), "um|dois|tres|quatro|");
    }

    #[test]
    fn colunas_que_a_primeira_passada_nao_viu() {
        let mut v = vec![p(
            "titulo_de_ponta_a_ponta_da_folha_inteira",
            100.0,
            50.0,
            90.0,
        )];
        for (i, y) in [100.0, 150.0, 200.0].into_iter().enumerate() {
            v.push(p(&format!("dir{i}"), 600.0, y - 4.0, 90.0));
            v.push(p(&format!("esq{i}"), 100.0, y, 90.0));
        }
        v.push(p(
            "rodape_de_ponta_a_ponta_da_folha_inteira",
            100.0,
            250.0,
            90.0,
        ));
        let r = frase(&fundir(vec![vec![], v]));
        let nomes: Vec<&str> = r.split('|').map(|t| &t[..t.len().min(6)]).collect();
        assert_eq!(
            nomes,
            ["titulo", "esq0", "esq1", "esq2", "dir0", "dir1", "dir2", "rodape", ""]
        );
    }

    #[test]
    fn texto_de_lado_tambem_forma_linha() {
        let v = |t: &str, y: f32| Palavra {
            de: [500.0, y],
            ate: [500.0, y + 100.0],
            ..p(t, 0.0, 0.0, 90.0)
        };
        assert_eq!(
            frase(&fundir(vec![vec![v("de", 100.0), v("lado", 220.0)]])),
            "de lado|"
        );
    }
}
