//! A tarefa de OCR: um PDF entra, e uma cópia com texto que se pode procurar e copiar sai na mesma pasta.
//! O original nunca é alterado. Todo arquivo provisório fica em Temporários e some no fim, dê certo ou não.

use crate::acordado::Acordado;
use crate::acrescimo::{Acrescimo, Fichas, Mudanca};
use crate::arquivos::{tranca, Arquivo, Estado};
use crate::camada::{Documento, Olhada, Situacao, Tela};
use crate::copia::{conferir_espaco, entregar, linhas, marcas, recusar_assinado, Provisorio};
use crate::equipe::{Equipe, Quem};
use crate::erro::{erro, Erro, Resultado};
use crate::leitor::{self, Leitor};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

#[derive(Deserialize, Clone)]
pub struct Opcoes {
    pub idiomas: Vec<String>,
    /// Pular páginas que já têm texto.
    pub pular: bool,
    pub endireitar: bool,
    /// Quem lê. Sem escolha, todos juntos.
    #[serde(default)]
    pub leitor: Quem,
}

/// O que se sabe de um PDF antes do OCR.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Exame {
    pub paginas: i32,
    /// Páginas olhadas. Num livro muito grande, é uma amostra.
    pub olhadas: i32,
    pub sem_texto: i32,
    pub com_texto: i32,
    pub assinado: bool,
}

#[derive(Serialize, Default, Debug)]
pub struct Feito {
    /// Ausente quando não havia nada a fazer, e então nenhuma cópia foi criada.
    #[serde(skip)]
    pub caminho: Option<PathBuf>,
    pub paginas: i32,
    /// Páginas que ganharam texto.
    pub lidas: i32,
    /// Já tinham texto.
    pub puladas: i32,
    /// Em branco, ou com desenhos em que não se achou letra nenhuma.
    pub sem_nada: i32,
    /// Páginas que não abriram. Ficaram como estavam.
    pub com_falha: i32,
    pub endireitadas: i32,
    pub era_pdfa: bool,
    pub nome_encurtado: bool,
}

fn exame(caminho: &Path, senha: Option<&str>) -> Resultado<Exame> {
    // Livro grande: olha páginas espalhadas por todo ele, por pouco mais de um segundo, em vez de todas em ordem.
    const AMOSTRA: i32 = 200;
    const PRESSA: Duration = Duration::from_millis(1200);
    let comeco = Instant::now();
    let doc = Documento::abrir(caminho, senha)?;
    let paginas = doc.paginas();
    let assinado = marcas(caminho)?.assinado || doc.assinado();
    let mut e = Exame {
        paginas,
        assinado,
        ..Exame::default()
    };
    if assinado {
        return Ok(e);
    }
    let olhadas = paginas.min(AMOSTRA);
    for i in 0..olhadas {
        if i >= 20 && comeco.elapsed() > PRESSA {
            break;
        }
        // Passos de 127, que é primo, percorrem a amostra inteira sem repetir nenhuma.
        let salto = if olhadas == 127 { i } else { i * 127 % olhadas };
        let n = (salto as i64 * paginas as i64 / olhadas as i64) as i32;
        match doc.situacao(n) {
            Ok(Situacao::SemTexto) => e.sem_texto += 1,
            Ok(Situacao::Vazia) | Err(_) => {}
            Ok(_) => e.com_texto += 1,
        }
        e.olhadas += 1;
    }
    Ok(e)
}

/// Quantas páginas um PDF fica aberto antes de ser fechado e reaberto. O PDFium guarda na memória toda imagem que abre.
const LOTE: usize = 16;

/// O original, aberto só para ler, e uma segunda abertura para ensaiar a retirada de um OCR antigo.
struct Leitura<'a> {
    original: &'a Path,
    senha: Option<&'a str>,
    pular: bool,
    aberto: Option<(Documento, Option<Documento>)>,
    usos: usize,
}

impl Leitura<'_> {
    fn aberto(&mut self) -> Resultado<&(Documento, Option<Documento>)> {
        self.usos += 1;
        if self.usos.is_multiple_of(LOTE) {
            self.aberto = None;
        }
        Ok(match &mut self.aberto {
            Some(a) => a,
            vazio => {
                let abrir = || Documento::abrir(self.original, self.senha);
                let ensaio = if self.pular { None } else { Some(abrir()?) };
                vazio.insert((abrir()?, ensaio))
            }
        })
    }

    fn olhar(&mut self, n: i32) -> Resultado<Olhada> {
        let pular = self.pular;
        let (doc, ensaio) = self.aberto()?;
        doc.olhar(n, pular, ensaio.as_ref())
    }
}

/// A cópia em que o texto entra, sempre dentro de Temporários.
struct Escrita<'a> {
    original: &'a Path,
    senha: Option<&'a str>,
    girar: bool,
    /// Já se sabe que este PDF não aceita acréscimo.
    inteiro: bool,
    provisorio: Provisorio,
    tamanho: u64,
    /// Aberto na primeira página lida.
    acrescimo: Option<(Fichas, Acrescimo<BufWriter<File>>)>,
    /// Tudo o que foi lido, para poder recomeçar pelo outro caminho se o primeiro não servir.
    lidas: Vec<(i32, Tela, leitor::Leitura)>,
    escritas: usize,
    feito: Feito,
}

impl Escrita<'_> {
    fn receber(&mut self, n: i32, tela: Tela, lido: leitor::Leitura) -> Resultado<()> {
        if tela.mudanca(n, &lido, self.girar).is_none() {
            // Nada de novo: ou a página não tem letras, ou as que tem já eram texto.
            if tela.ocupado.is_empty() {
                self.feito.sem_nada += 1;
            } else {
                self.feito.puladas += 1;
            }
            return Ok(());
        }
        self.feito.lidas += 1;
        if lido.angulo != 0.0 || (self.girar && lido.quartos != 0) {
            self.feito.endireitadas += 1;
        }
        self.lidas.push((n, tela, lido));
        if !self.inteiro && self.lidas.len() - self.escritas >= LOTE {
            self.acrescentar()?;
        }
        Ok(())
    }

    /// Escreve as páginas lidas que ainda faltam. Se o PDF não aceitar, passa para o outro caminho em vez de falhar.
    fn acrescentar(&mut self) -> Resultado<()> {
        match self.tentar_acrescentar() {
            Err(e) if e.codigo == "formato" => {
                self.acrescimo = None;
                self.inteiro = true;
                Ok(())
            }
            r => r,
        }
    }

    fn tentar_acrescentar(&mut self) -> Resultado<()> {
        let abrir = || Documento::abrir(self.original, self.senha);
        if self.acrescimo.is_none() {
            let mut origem = File::open(self.original)?;
            let mut inicio = [0; 5];
            origem.read_exact(&mut inicio)?;
            if &inicio != b"%PDF-" {
                return erro("formato", "O arquivo não começa como PDF.");
            }
            self.tamanho = fs::metadata(self.original)?.len();
            let (fichas, _) = abrir()?.colher(&[], self.tamanho)?;
            origem.rewind()?;
            let mut copia = File::create(&self.provisorio.0)?;
            io::copy(&mut origem, &mut copia)?;
            let saida = BufWriter::with_capacity(1 << 20, copia);
            let a = Acrescimo::novo(saida, self.tamanho, &fichas);
            self.acrescimo = Some((fichas, a));
        }
        let (_, a) = self.acrescimo.as_mut().expect("criado acima");
        for lote in self.lidas[self.escritas..].chunks(LOTE) {
            let paginas: Vec<i32> = lote.iter().map(|l| l.0).collect();
            let (fichas, artes) = abrir()?.colher(&paginas, self.tamanho)?;
            for ((n, tela, lido), arte) in lote.iter().zip(artes) {
                if let Some(m) = tela.mudanca(*n, lido, self.girar) {
                    a.pagina(&fichas, &Mudanca { arte, ..m })?;
                }
            }
        }
        self.escritas = self.lidas.len();
        Ok(())
    }

    /// Escreve o arquivo inteiro de novo, pelo PDFium. Mais lento e com mais memória, mas aceita qualquer PDF que abra.
    fn regravar(&mut self, parar: &AtomicBool) -> Resultado<()> {
        let mut doc = Documento::abrir(self.original, self.senha)?;
        for (n, tela, lido) in &self.lidas {
            if parar.load(Ordering::Relaxed) {
                return Ok(());
            }
            doc.escrever(*n, tela, lido, self.girar)?;
        }
        let f = File::create(&self.provisorio.0)?;
        doc.regravar(BufWriter::with_capacity(1 << 20, f))
    }

    /// Fecha a cópia e a abre de novo para conferir, antes de entregar.
    fn terminar(mut self, parar: &AtomicBool) -> Resultado<(Provisorio, Feito)> {
        if self.lidas.is_empty() {
            return Ok((self.provisorio, self.feito));
        }
        if !self.inteiro {
            self.acrescentar()?;
        }
        if let Some((fichas, a)) = self.acrescimo.take() {
            a.terminar(&fichas)?;
        }
        if self.inteiro || !self.conferir()? {
            self.regravar(parar)?;
            if !parar.load(Ordering::Relaxed) && !self.conferir()? {
                return erro(
                    "outro",
                    "O resultado saiu com defeito e foi descartado. O original está intacto.",
                );
            }
        }
        File::options()
            .write(true)
            .open(&self.provisorio.0)?
            .sync_all()?;
        Ok((self.provisorio, self.feito))
    }

    /// O resultado abre, tem todas as páginas, e o texto está nas que foram lidas (até doze delas, espalhadas)?
    fn conferir(&self) -> Resultado<bool> {
        let Ok(doc) = Documento::abrir(&self.provisorio.0, self.senha) else {
            return Ok(false);
        };
        let passo = self.lidas.len().div_ceil(12);
        Ok(doc.paginas() == self.feito.paginas
            && self
                .lidas
                .iter()
                .step_by(passo)
                .all(|l| doc.situacao(l.0).is_ok_and(|s| s == Situacao::Lida)))
    }
}

fn fazer(
    original: &Path,
    senha: Option<&str>,
    temporarios: &Path,
    op: &Opcoes,
    parar: &AtomicBool,
    avisar: &(dyn Fn(i32, i32) + Sync),
) -> Resultado<Feito> {
    let doc = Documento::abrir(original, senha)?;
    let paginas = doc.paginas();
    let marcas = marcas(original)?;
    if marcas.assinado || doc.assinado() {
        return recusar_assinado();
    }
    drop(doc);
    fs::create_dir_all(temporarios)?;
    let pasta = original.parent().unwrap_or(original);
    // O original de novo e a camada de texto.
    let preciso = fs::metadata(original)?.len() + paginas as u64 * 60_000;
    conferir_espaco(preciso, [temporarios, pasta])?;
    // Erro de idioma aparece antes de qualquer trabalho.
    let primeiro = Mutex::new(Some(Leitor::novo(&op.idiomas)?));
    let equipe = Equipe::nova(op.leitor, &op.idiomas, linhas(i32::MAX))?;

    let leitura = Mutex::new(Leitura {
        original,
        senha,
        pular: op.pular,
        aberto: None,
        usos: 0,
    });
    let escrita = Mutex::new(Escrita {
        original,
        senha,
        girar: op.endireitar,
        // Trocar um OCR antigo exige mudar o que já estava escrito, e não só acrescentar.
        inteiro: !op.pular || marcas.geracoes,
        provisorio: Provisorio::em(temporarios, "ocr"),
        tamanho: 0,
        acrescimo: None,
        lidas: vec![],
        escritas: 0,
        feito: Feito {
            paginas,
            era_pdfa: marcas.pdfa,
            ..Feito::default()
        },
    });
    let falha: Mutex<Option<Erro>> = Mutex::new(None);
    let (proxima, prontas) = (AtomicI32::new(0), AtomicI32::new(0));
    let desistir = AtomicBool::new(false);
    avisar(0, paginas);

    let trabalho = || -> Resultado<()> {
        let mut leitor = tranca(&primeiro).take();
        loop {
            let n = proxima.fetch_add(1, Ordering::Relaxed);
            if n >= paginas || parar.load(Ordering::Relaxed) || desistir.load(Ordering::Relaxed) {
                return Ok(());
            }
            let olhada = tranca(&leitura).olhar(n);
            match olhada {
                Ok(Olhada::Pular(Situacao::Vazia)) => tranca(&escrita).feito.sem_nada += 1,
                Ok(Olhada::Pular(_)) => tranca(&escrita).feito.puladas += 1,
                Err(e) if e.codigo == "corrompido" => tranca(&escrita).feito.com_falha += 1,
                Err(e) => return Err(e),
                Ok(Olhada::Ler(mut tela)) => {
                    let l = match &mut leitor {
                        Some(l) => l,
                        vazio => vazio.insert(Leitor::novo(&op.idiomas)?),
                    };
                    let f = &tela.figura;
                    let cores = || tranca(&leitura).aberto()?.0.cores(n, f.w, f.h);
                    let lido = l.ler(f, op.endireitar && !tela.anotada, parar, &cores, &equipe)?;
                    tela.figura.cinza = vec![]; // daqui em diante só importam as medidas
                    tranca(&escrita).receber(n, tela, lido)?;
                }
            }
            avisar(prontas.fetch_add(1, Ordering::Relaxed) + 1, paginas);
        }
    };
    std::thread::scope(|s| {
        for _ in 0..linhas(paginas) {
            s.spawn(|| {
                if let Err(e) = trabalho() {
                    desistir.store(true, Ordering::Relaxed);
                    tranca(&falha).get_or_insert(e);
                }
            });
        }
    });

    let cancelado = || erro("cancelado", "Cancelado. O original está intacto.");
    if parar.load(Ordering::Relaxed) {
        return cancelado();
    }
    if let Some(e) = tranca(&falha).take() {
        return Err(e);
    }
    drop(leitura);
    let escrita = escrita.into_inner().unwrap_or_else(|e| e.into_inner());
    let (provisorio, mut feito) = escrita.terminar(parar)?;
    if feito.lidas == 0 {
        return Ok(feito);
    }
    if parar.load(Ordering::Relaxed) {
        return cancelado();
    }
    let (caminho, cortou) = entregar(&provisorio.0, original, " (OCR)", "pdf")?;
    feito.caminho = Some(caminho);
    feito.nome_encurtado = cortou;
    Ok(feito)
}

/// O resultado, como a tela o recebe.
#[derive(Serialize)]
pub struct Resposta {
    #[serde(flatten)]
    feito: Feito,
    /// A cópia nova, já na lista.
    arquivo: Option<Arquivo>,
}

#[tauri::command(async)]
pub fn examinar(estado: State<Estado>, id: u32) -> Resultado<Exame> {
    let (c, s) = estado.caminho(id)?;
    exame(&c, s.as_deref())
}

/// Um arquivo por vez. O andamento chega à tela pelo aviso "ocr": páginas prontas e total.
#[tauri::command(async)]
pub fn fazer_ocr(
    app: AppHandle,
    estado: State<Estado>,
    id: u32,
    opcoes: Opcoes,
) -> Resultado<Resposta> {
    let (c, s) = estado.caminho(id)?;
    let _tarefa = estado.ocupar(&c)?;
    let _acordado = Acordado::novo();
    let avisar = |prontas: i32, total: i32| {
        let _ = app.emit("ocr", (prontas, total));
    };
    let mut feito = fazer(
        &c,
        s.as_deref(),
        &estado.temporarios(),
        &opcoes,
        estado.parar(),
        &avisar,
    )?;
    let arquivo = feito
        .caminho
        .take()
        .and_then(|c| estado.incluir_resultado(id, c));
    Ok(Resposta { feito, arquivo })
}

#[tauri::command(async)]
pub fn parar(estado: State<Estado>) {
    estado.parar().store(true, Ordering::Relaxed);
}

/// A pessoa confirmou que quer fechar o app no meio de uma tarefa.
#[tauri::command(async)]
pub fn fechar(app: AppHandle, estado: State<Estado>) {
    estado.encerrar();
    app.exit(0);
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::{escaneado, pdf, Pasta};

    fn opcoes() -> Opcoes {
        Opcoes {
            idiomas: vec!["por".into()],
            pular: true,
            endireitar: true,
            leitor: Quem::Auto,
        }
    }

    /// Faz o OCR de um arquivo da pasta e confere que Temporários ficou vazio, dê no que der.
    fn faz(p: &Pasta, nome: &str, op: &Opcoes) -> Resultado<Feito> {
        let t = p.0.join("Temporários");
        let nunca = AtomicBool::new(false);
        let r = fazer(&p.0.join(nome), None, &t, op, &nunca, &|_, _| {});
        assert_eq!(fs::read_dir(&t).map_or(0, |d| d.count()), 0);
        r
    }

    fn digitalizado(p: &Pasta, nome: &str, paginas: &[&str]) {
        let modelo = p.0.join("modelo");
        fs::write(&modelo, pdf(paginas, "", "")).unwrap();
        fs::write(p.0.join(nome), escaneado(&modelo, paginas.len() as i32)).unwrap();
        fs::remove_file(modelo).unwrap();
    }

    #[test]
    fn foto_vira_texto_e_o_original_fica_igual() {
        let p = Pasta::nova("ocr");
        digitalizado(&p, "Livro.pdf", &["O rato leu o livro", "", "Fim da obra"]);
        let original = fs::read(p.0.join("Livro.pdf")).unwrap();
        let e = exame(&p.0.join("Livro.pdf"), None).unwrap();
        assert_eq!((e.paginas, e.sem_texto, e.com_texto), (3, 3, 0));

        let f = faz(&p, "Livro.pdf", &opcoes()).unwrap();
        assert_eq!((f.paginas, f.lidas, f.sem_nada, f.puladas), (3, 2, 1, 0));
        assert_eq!(p.nomes(), ["Livro (OCR).pdf", "Livro.pdf"]);
        assert_eq!(fs::read(p.0.join("Livro.pdf")).unwrap(), original);
        let copia = f.caminho.unwrap();
        assert!(
            fs::read(&copia).unwrap().starts_with(&original),
            "a cópia traz o original inteiro, sem recomprimir nada"
        );
        let t = crate::paginas::texto(&copia, None, 0).unwrap();
        let frase: Vec<&str> = t.iter().map(|w| w.t.as_str()).collect();
        assert_eq!(frase.join(" "), "O rato leu o livro");
        // O modelo foi escrito a 100 pontos da esquerda e 700 da base, numa folha de 595 x 842.
        assert!((t[0].x - 100.0 / 595.0).abs() < 0.02, "{t:?}");
        assert!(
            t[0].y < 142.0 / 842.0 && t[0].y + t[0].h > 135.0 / 842.0,
            "{t:?}"
        );

        // De novo: não substitui a primeira cópia. E a cópia, que já tem texto, não gera outra.
        faz(&p, "Livro.pdf", &opcoes()).unwrap();
        let f = faz(&p, "Livro (OCR).pdf", &opcoes()).unwrap();
        assert!(f.caminho.is_none() && f.puladas == 2, "{f:?}");
        assert_eq!(
            p.nomes(),
            ["Livro (OCR) (2).pdf", "Livro (OCR).pdf", "Livro.pdf"]
        );
        // Refazer a leitura troca o texto antigo, em vez de escrever por cima dele.
        let tudo = Opcoes {
            pular: false,
            ..opcoes()
        };
        let f = faz(&p, "Livro (OCR).pdf", &tudo).unwrap();
        let t = crate::paginas::texto(&f.caminho.unwrap(), None, 0).unwrap();
        assert_eq!(t.len(), 5, "{t:?}");
        assert!(p.nomes().contains(&"Livro (OCR) (3).pdf".to_owned()));
    }

    /// Foto de documento, deitada, com fundo estampado e letras de várias cores. Tudo inventado.
    #[test]
    fn documento_fotografado_de_lado() {
        let p = Pasta::nova("carteira");
        let modelo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/carteira-inventada.pdf");
        fs::copy(modelo, p.0.join("Carteira.pdf")).unwrap();
        let f = faz(&p, "Carteira.pdf", &opcoes()).unwrap();
        assert_eq!((f.lidas, f.endireitadas), (1, 1));
        let t = crate::paginas::texto(&f.caminho.unwrap(), None, 0).unwrap();
        let lido: Vec<&str> = t.iter().map(|w| w.t.as_str()).collect();
        for w in
            "ESTADO TOCA GRANDE IDENTIFICAÇÃO ULPIANO ANACLETO BERENICE QUEIJO FILIAÇÃO NATURALIDADE OBSERVAÇÃO 14/03/1962 NITERÓI/RJ SECRETARIA CIVIL IDENTIDADE".split(' ')
        {
            assert!(lido.contains(&w), "faltou {w}: {lido:?}");
        }
        // Em pé, o nome da pessoa vem antes do nome do pai, e as linhas são mais largas do que altas.
        let onde = |x: &str| t.iter().find(|w| w.t == x).unwrap();
        assert!(onde("ULPIANO").y < onde("ANACLETO").y);
        assert!(onde("BERENICE").x < onde("QUEIJO").x);
    }

    /// Página quase toda boa, com o título em letras grandes que o Tesseract sozinho lê "PonTIFÍCIA".
    #[test]
    fn titulo_de_diploma_em_versalete() {
        let p = Pasta::nova("diploma");
        let modelo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/diploma-inventado.pdf");
        fs::copy(modelo, p.0.join("Diploma.pdf")).unwrap();
        let f = faz(&p, "Diploma.pdf", &opcoes()).unwrap();
        let t = crate::paginas::texto(&f.caminho.unwrap(), None, 0).unwrap();
        let lido = t.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ");
        for trecho in [
            "PONTIFÍCIA ACADEMIA DA BIBLIOTECA DE ALEXANDRIA",
            "ULPIANO ROEDOR DE ALMEIDA",
            "portador da cédula nº 123456789,",
        ] {
            assert!(lido.contains(trecho), "faltou {trecho}: {lido}");
        }
    }

    /// Cada leitor, sozinho, lê a carteira deitada, põe a página em pé e deixa as palavras no lugar.
    #[test]
    fn um_leitor_so_da_conta_da_pagina_de_lado() {
        let p = Pasta::nova("sozinho");
        let modelo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/carteira-inventada.pdf");
        fs::copy(modelo, p.0.join("Carteira.pdf")).unwrap();
        let mut quais = vec![Quem::Tesseract, Quem::Paddle];
        if cfg!(target_os = "macos") {
            quais.extend([Quem::VisionFast, Quem::VisionAccurate]);
        }
        for leitor in quais {
            let op = Opcoes { leitor, ..opcoes() };
            let f = faz(&p, "Carteira.pdf", &op).unwrap();
            assert_eq!((f.lidas, f.endireitadas), (1, 1), "{leitor:?}");
            let t = crate::paginas::texto(&f.caminho.unwrap(), None, 0).unwrap();
            let lido = t.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ");
            assert!(lido.contains("ROEDOR"), "{leitor:?}: {lido}");
        }
        let grego = Opcoes {
            idiomas: vec!["grc".into()],
            leitor: Quem::Paddle,
            ..opcoes()
        };
        let e = faz(&p, "Carteira.pdf", &grego).unwrap_err();
        assert_eq!(e.codigo, "idioma");
    }

    /// O leitor do macOS mede de outro jeito. As palavras dele têm de cair no mesmo lugar que as do Tesseract.
    #[cfg(target_os = "macos")]
    #[test]
    fn leitor_do_mac_poe_as_palavras_no_lugar() {
        let modelo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/digitalizado.pdf");
        let mut l = Leitura {
            original: &modelo,
            senha: None,
            pular: true,
            aberto: None,
            usos: 0,
        };
        let Ok(Olhada::Ler(tela)) = l.olhar(0) else {
            panic!("a página devia precisar de OCR")
        };
        let (f, parar) = (&tela.figura, AtomicBool::new(false));
        let nunca = || erro("teste", "Não devia precisar das cores.");
        let certas = Leitor::novo(&opcoes().idiomas)
            .unwrap()
            .ler(f, false, &parar, &nunca, &Equipe::default())
            .unwrap()
            .palavras;
        let visao = crate::visao::Visao::nova(&opcoes().idiomas, false).unwrap();
        let dele = visao.ler(f, &parar).unwrap();
        assert!(dele.len() > 5 && dele[dele.len() - 1].fim_da_linha);
        let no_lugar = |p: &crate::leitor::Palavra| {
            certas.iter().any(|c| {
                let perto = |a: f32, b: f32| (a - b).abs() < 0.5 * c.alto;
                c.texto == p.texto
                    && perto(c.de[0], p.de[0])
                    && perto(c.de[1], p.de[1])
                    && perto(c.ate[0], p.ate[0])
                    && (0.6..1.6).contains(&(p.alto / c.alto))
            })
        };
        let n = dele.iter().filter(|p| no_lugar(p)).count();
        assert!(n * 10 >= dele.len() * 8, "{n} de {}: {dele:?}", dele.len());
        parar.store(true, Ordering::Relaxed);
        assert!(visao.ler(f, &parar).is_none());
    }

    #[test]
    fn cancelar_e_rapido_e_nao_deixa_rastro() {
        let p = Pasta::nova("cancelar");
        digitalizado(&p, "Longo.pdf", &["Uma linha para ler"; 24]);
        let t = p.0.join("Temporários");
        let (parar, quando) = (AtomicBool::new(false), Mutex::new(None));
        let r = fazer(
            &p.0.join("Longo.pdf"),
            None,
            &t,
            &opcoes(),
            &parar,
            &|n, _| {
                if n == 17 {
                    parar.store(true, Ordering::Relaxed);
                    *tranca(&quando) = Some(Instant::now());
                }
            },
        );
        assert_eq!(r.unwrap_err().codigo, "cancelado");
        assert!(tranca(&quando).unwrap().elapsed() < Duration::from_secs(2));
        assert_eq!(p.nomes(), ["Longo.pdf"]);
        assert_eq!(fs::read_dir(&t).unwrap().count(), 0);
    }

    #[test]
    fn recusa_antes_de_comecar() {
        let p = Pasta::nova("recusa");
        let mut assinado = pdf(&["Contrato"], "", "");
        assinado.extend(b"\n% /ByteRange [0 10 20 30]");
        fs::write(p.0.join("assinado.pdf"), assinado).unwrap();
        p.arquivo("lixo.pdf", "isto não é um PDF");
        fs::write(p.0.join("texto.pdf"), pdf(&["Texto de verdade"], "", "")).unwrap();
        assert!(exame(&p.0.join("assinado.pdf"), None).unwrap().assinado);
        let codigo = |nome: &str, op: &Opcoes| faz(&p, nome, op).unwrap_err().codigo;
        assert_eq!(codigo("assinado.pdf", &opcoes()), "assinado");
        assert_eq!(codigo("lixo.pdf", &opcoes()), "corrompido");
        for idiomas in [vec![], vec!["xx".to_owned()], vec!["../por".to_owned()]] {
            let op = Opcoes {
                idiomas,
                ..opcoes()
            };
            assert_eq!(codigo("texto.pdf", &op), "idioma");
        }
        // Texto de verdade não é trocado, nem quando a pessoa manda não pular.
        for pular in [true, false] {
            let f = faz(&p, "texto.pdf", &Opcoes { pular, ..opcoes() }).unwrap();
            assert!(f.caminho.is_none() && f.puladas == 1, "{f:?}");
        }
        assert_eq!(p.nomes(), ["assinado.pdf", "lixo.pdf", "texto.pdf"]);
    }

    /// Para conferências à mão, com arquivos de verdade:
    /// Com RATO_PARAR=1500, cancela depois de um segundo e meio e diz quanto demorou para parar.
    /// Com RATO_LEITOR=paddle, só ele lê.
    /// RATO_OCR=arquivo.pdf RATO_IDIOMAS=por+fra cargo test na_mao -- --ignored --nocapture
    #[test]
    #[ignore]
    fn na_mao() {
        let v = |n: &str| std::env::var(n).unwrap_or_default();
        let op = Opcoes {
            idiomas: v("RATO_IDIOMAS").split('+').map(str::to_owned).collect(),
            pular: v("RATO_TUDO").is_empty(),
            endireitar: v("RATO_TORTO").is_empty(),
            leitor: serde_json::from_value(v("RATO_LEITOR").into()).unwrap_or_default(),
        };
        let temporarios = std::env::temp_dir().join("rato-na-mao");
        for a in v("RATO_OCR").split(';') {
            let t = std::time::Instant::now();
            let parar = AtomicBool::new(false);
            let r = std::thread::scope(|s| {
                if let Ok(ms) = v("RATO_PARAR").parse() {
                    let parar = &parar;
                    s.spawn(move || {
                        std::thread::sleep(Duration::from_millis(ms));
                        parar.store(true, Ordering::Relaxed);
                    });
                }
                fazer(
                    Path::new(a),
                    Some(&v("RATO_SENHA"))
                        .filter(|s| !s.is_empty())
                        .map(|s| s.as_str()),
                    &temporarios,
                    &op,
                    &parar,
                    &|_, _| {},
                )
            });
            println!("{a}\n  {:?} {r:?}", t.elapsed());
        }
        assert_eq!(fs::read_dir(&temporarios).map_or(0, |d| d.count()), 0);
    }
}
