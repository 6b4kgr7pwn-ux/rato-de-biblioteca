//! A lista de PDFs escolhidos. A tela só conhece o número de cada um: nunca pede um arquivo pelo caminho, e por isso
//! não alcança nada que a pessoa não tenha escolhido, arrastado ou passado na abertura do app.

use crate::equipe::{escolhas, Escolha};
use crate::erro::{erro, Resultado};
use crate::janela::sozinho;
use crate::paginas::{self, Detalhes, Palavra};
use crate::renomear::{Entrada, Historico};
use crate::restos::{self, Resto};
use crate::trabalho::{Conteudo, Ficou, Temporarios, Trabalho};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

const MAXIMO: usize = 2000;

struct Item {
    caminho: PathBuf,
    /// Só na memória, e some quando o app fecha.
    senha: Option<String>,
}

#[derive(Default)]
struct Lista {
    ultimo: u32,
    itens: BTreeMap<u32, Item>,
    /// PDFs achados em subpastas, à espera da resposta da pessoa.
    em_subpastas: Vec<PathBuf>,
    /// Os arquivos pedidos na abertura do app só entram uma vez.
    aberta: bool,
}

pub struct Estado {
    lista: Mutex<Lista>,
    historico: Mutex<Historico>,
    trabalho: Trabalho,
    /// O arquivo que está em OCR ou em compactação. Um por vez, e ninguém muda o nome dele no meio.
    em_tarefa: Mutex<Option<PathBuf>>,
    parar: AtomicBool,
}

/// Enquanto existe, há uma tarefa em andamento.
pub struct Tarefa<'a>(&'a Estado);
impl Drop for Tarefa<'_> {
    fn drop(&mut self) {
        *tranca(&self.0.em_tarefa) = None;
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Arquivo {
    id: u32,
    arquivo: String,
    pasta: String,
    bytes: u64,
    /// Está só na nuvem: ler o conteúdo faria o sistema baixá-lo.
    nuvem: bool,
}

#[derive(Serialize, Clone, Default, Debug)]
pub struct Recebidos {
    novos: Vec<Arquivo>,
    /// Não são PDF.
    outros: usize,
    /// Já estavam na lista.
    repetidos: usize,
    em_subpastas: usize,
    /// A lista chegou ao máximo e o resto ficou de fora.
    cheia: bool,
}

#[derive(Serialize)]
pub struct Inicio {
    ajustes: Option<serde_json::Value>,
    tem_historico: bool,
    leitores: Vec<Escolha>,
    recebidos: Recebidos,
}

/// O que a aba Info mostra: a pasta do app e o que o sistema criou fora dela.
#[derive(Serialize)]
pub struct Tudo {
    #[serde(flatten)]
    conteudo: Conteudo,
    sistema: Vec<Resto>,
}

#[derive(Serialize)]
pub struct Desfeito {
    #[serde(flatten)]
    entrada: Entrada,
    /// Número na lista, se o arquivo ainda estiver nela.
    arquivo: Option<u32>,
}

pub fn tranca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn e_pdf(p: &Path) -> bool {
    let oculto = p
        .file_name()
        .is_none_or(|n| n.to_string_lossy().starts_with('.'));
    !oculto && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

#[cfg(target_os = "macos")]
fn so_na_nuvem(m: &Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const SF_DATALESS: u32 = 0x4000_0000;
    m.st_flags() & SF_DATALESS != 0
}

#[cfg(windows)]
fn so_na_nuvem(m: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // OFFLINE, RECALL_ON_OPEN e RECALL_ON_DATA_ACCESS
    m.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) != 0
}

#[cfg(not(any(target_os = "macos", windows)))]
fn so_na_nuvem(_: &Metadata) -> bool {
    false
}

fn descrever(id: u32, caminho: &Path) -> Arquivo {
    let m = fs::metadata(caminho).ok();
    Arquivo {
        id,
        arquivo: caminho
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        pasta: caminho
            .parent()
            .unwrap_or(caminho)
            .to_string_lossy()
            .into_owned(),
        bytes: m.as_ref().map_or(0, Metadata::len),
        nuvem: m.as_ref().is_some_and(so_na_nuvem),
    }
}

/// PDFs soltos na pasta e, à parte, os que estão nas subpastas. Não segue atalhos.
fn varrer(pasta: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut aqui, mut abaixo) = (vec![], vec![]);
    let mut fila = vec![pasta.to_path_buf()];
    while let Some(p) = fila.pop() {
        for item in fs::read_dir(&p).into_iter().flatten().flatten() {
            let Ok(tipo) = item.file_type() else { continue };
            let c = item.path();
            if tipo.is_dir() && !item.file_name().to_string_lossy().starts_with('.') {
                fila.push(c);
            } else if tipo.is_file() && e_pdf(&c) {
                if p == pasta { &mut aqui } else { &mut abaixo }.push(c);
            }
        }
        if abaixo.len() > MAXIMO {
            break;
        }
    }
    // Ordem de quem lê, e não a do computador, que põe todas as maiúsculas antes das minúsculas.
    for l in [&mut aqui, &mut abaixo] {
        l.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
    }
    (aqui, abaixo)
}

impl Estado {
    pub fn novo(pessoal: &Path) -> Self {
        let trabalho = Trabalho::em(pessoal);
        // Com outra janela do app aberta, os temporários podem ser dela.
        if sozinho() {
            let _ = trabalho.esvaziar();
        }
        crate::visao::limpar();
        Estado {
            lista: Mutex::default(),
            historico: Mutex::new(Historico::abrir(trabalho.clone())),
            trabalho,
            em_tarefa: Mutex::default(),
            parar: AtomicBool::new(false),
        }
    }

    pub fn receber(&self, caminhos: Vec<PathBuf>) -> Recebidos {
        let mut r = Recebidos::default();
        let (mut pdfs, mut abaixo) = (vec![], vec![]);
        for c in caminhos {
            if c.is_dir() {
                let (a, b) = varrer(&c);
                pdfs.extend(a);
                abaixo.extend(b);
            } else if e_pdf(&c) && c.is_file() {
                pdfs.push(c);
            } else {
                r.outros += 1;
            }
        }
        let mut l = tranca(&self.lista);
        l.incluir(pdfs, &mut r);
        r.em_subpastas = abaixo.len();
        l.em_subpastas = abaixo;
        r
    }

    /// A abertura da tela. Se a tela for recarregada, devolve a lista que já existia, em vez de recusar tudo como repetido.
    fn comecar(&self, pedidos: Vec<PathBuf>) -> Recebidos {
        let primeira = !std::mem::replace(&mut tranca(&self.lista).aberta, true);
        let mut r = self.receber(if primeira { pedidos } else { vec![] });
        let l = tranca(&self.lista);
        r.novos = l
            .itens
            .iter()
            .map(|(id, i)| descrever(*id, &i.caminho))
            .collect();
        r
    }

    pub fn ocupar(&self, caminho: &Path) -> Resultado<Tarefa<'_>> {
        let mut t = tranca(&self.em_tarefa);
        if t.is_some() {
            return erro("ocupado", "Já há uma tarefa em andamento.");
        }
        *t = Some(caminho.to_path_buf());
        self.parar.store(false, Ordering::Relaxed);
        Ok(Tarefa(self))
    }

    pub fn ocupado(&self) -> bool {
        tranca(&self.em_tarefa).is_some()
    }

    pub fn parar(&self) -> &AtomicBool {
        &self.parar
    }

    /// Pede para parar e espera a limpeza dos provisórios, por alguns segundos no máximo.
    pub fn encerrar(&self) {
        self.parar.store(true, Ordering::Relaxed);
        for _ in 0..100 {
            if !self.ocupado() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    pub fn temporarios(&self) -> Temporarios<'_> {
        self.trabalho.temporarios()
    }

    #[cfg(windows)]
    pub fn janela(&self) -> PathBuf {
        self.trabalho.janela()
    }

    fn livre(&self, caminho: &Path) -> Resultado<()> {
        if tranca(&self.em_tarefa).as_deref() == Some(caminho) {
            return erro(
                "ocupado",
                "Este arquivo está em uso por uma tarefa. Espere terminar para mudar o nome dele.",
            );
        }
        Ok(())
    }

    /// Põe na lista o resultado de uma tarefa. A senha do original também abre a cópia.
    pub fn incluir_resultado(&self, original: u32, caminho: PathBuf) -> Option<Arquivo> {
        let mut l = tranca(&self.lista);
        let mut r = Recebidos::default();
        l.incluir(vec![caminho], &mut r);
        let novo = r.novos.pop()?;
        let senha = l.itens.get(&original).and_then(|i| i.senha.clone());
        l.itens.get_mut(&novo.id)?.senha = senha;
        Some(novo)
    }

    pub fn caminho(&self, id: u32) -> Resultado<(PathBuf, Option<String>)> {
        match tranca(&self.lista).itens.get(&id) {
            Some(i) => Ok((i.caminho.clone(), i.senha.clone())),
            None => erro("sumiu", "Esse arquivo não está mais na lista."),
        }
    }

    fn renomear(&self, id: u32, novo: &str) -> Resultado<Entrada> {
        let (atual, _) = self.caminho(id)?;
        self.livre(&atual)?;
        let e = tranca(&self.historico).renomear(&atual, novo)?;
        if let Some(i) = tranca(&self.lista).itens.get_mut(&id) {
            i.caminho = e.pasta.join(&e.para);
        }
        Ok(e)
    }

    fn desfazer(&self, id: u64) -> Resultado<Desfeito> {
        let antes = tranca(&self.historico).recentes(usize::MAX);
        if let Some(e) = antes.iter().find(|e| e.id == id) {
            self.livre(&e.pasta.join(&e.para))?;
        }
        let e = tranca(&self.historico).desfazer(id)?;
        let agora = e.pasta.join(&e.para);
        let mut l = tranca(&self.lista);
        let achado = l.itens.iter_mut().find(|(_, i)| i.caminho == agora);
        let arquivo = achado.map(|(id, i)| {
            i.caminho = e.pasta.join(&e.de);
            *id
        });
        Ok(Desfeito {
            entrada: e,
            arquivo,
        })
    }
}

impl Lista {
    fn incluir(&mut self, caminhos: Vec<PathBuf>, r: &mut Recebidos) {
        for c in caminhos {
            if self.itens.values().any(|i| i.caminho == c) {
                r.repetidos += 1;
            } else if self.itens.len() >= MAXIMO {
                r.cheia = true;
            } else {
                self.ultimo += 1;
                r.novos.push(descrever(self.ultimo, &c));
                let item = Item {
                    caminho: c,
                    senha: None,
                };
                self.itens.insert(self.ultimo, item);
            }
        }
    }
}

/// Arrastar arquivos para a janela. O sistema entrega os caminhos aqui, e a tela recebe só a lista pronta.
pub fn arrastar(app: &AppHandle, e: &tauri::DragDropEvent) {
    use tauri::DragDropEvent::*;
    let _ = match e {
        Enter { .. } => app.emit("arrasto", true),
        Leave => app.emit("arrasto", false),
        Drop { paths, .. } => {
            let _ = app.emit("arrasto", false);
            let (app, paths) = (app.clone(), paths.clone());
            // Fora da janela principal, porque uma pasta grande pode demorar.
            std::thread::spawn(move || {
                let r = app.state::<Estado>().receber(paths);
                let _ = app.emit("arquivos", r);
            });
            Ok(())
        }
        _ => Ok(()),
    };
}

#[tauri::command(async)]
pub fn inicio(estado: State<Estado>) -> Inicio {
    let pedidos: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.exists())
        .collect();
    let ajustes = estado.trabalho.ler("ajustes.json").and_then(|t| {
        serde_json::from_str(&t)
            .map_err(|_| estado.trabalho.separar_danificado("ajustes.json"))
            .ok()
    });
    Inicio {
        ajustes,
        tem_historico: !tranca(&estado.historico).recentes(1).is_empty(),
        leitores: escolhas(),
        recebidos: estado.comecar(pedidos),
    }
}

/// Abre a janela do sistema para escolher PDFs ou uma pasta.
#[tauri::command(async)]
pub fn escolher(
    app: AppHandle,
    janela: WebviewWindow,
    estado: State<Estado>,
    pasta: bool,
) -> Resultado<Recebidos> {
    let (manda, recebe) = mpsc::channel();
    // O macOS só aceita essa janela na linha principal do programa.
    let pediu = app.run_on_main_thread(move || {
        let d = rfd::FileDialog::new().set_parent(&janela);
        let r = if pasta {
            d.set_title("Escolher uma pasta com PDFs").pick_folders()
        } else {
            d.set_title("Escolher PDFs")
                .add_filter("PDF", &["pdf", "PDF"])
                .pick_files()
        };
        let _ = manda.send(r.unwrap_or_default());
    });
    if pediu.is_err() {
        return erro("outro", "Não consegui abrir a janela de escolha.");
    }
    let escolhidos = recebe.recv().unwrap_or_default();
    Ok(if escolhidos.is_empty() {
        Recebidos::default()
    } else {
        estado.receber(escolhidos)
    })
}

#[tauri::command(async)]
pub fn subpastas(estado: State<Estado>, incluir: bool) -> Recebidos {
    let mut r = Recebidos::default();
    let mut l = tranca(&estado.lista);
    let achados = std::mem::take(&mut l.em_subpastas);
    if incluir {
        l.incluir(achados, &mut r);
    }
    r
}

/// Tira da lista. O arquivo continua no computador.
#[tauri::command(async)]
pub fn tirar(estado: State<Estado>, id: u32) {
    tranca(&estado.lista).itens.remove(&id);
}

#[tauri::command(async)]
pub fn detalhes(estado: State<Estado>, id: u32, senha: Option<String>) -> Resultado<Detalhes> {
    let (caminho, guardada) = estado.caminho(id)?;
    let usar = senha.or(guardada);
    let d = paginas::detalhes(&caminho, usar.as_deref())?;
    if let Some(i) = tranca(&estado.lista).itens.get_mut(&id) {
        i.senha = usar;
    }
    Ok(d)
}

#[tauri::command(async)]
pub fn pagina(
    estado: State<Estado>,
    id: u32,
    numero: i32,
    largura: u32,
    altura: u32,
) -> Resultado<tauri::ipc::Response> {
    let (c, s) = estado.caminho(id)?;
    paginas::desenhar(&c, s.as_deref(), numero, largura, altura).map(tauri::ipc::Response::new)
}

#[tauri::command(async)]
pub fn texto(estado: State<Estado>, id: u32, numero: i32) -> Resultado<Vec<Palavra>> {
    let (c, s) = estado.caminho(id)?;
    paginas::texto(&c, s.as_deref(), numero)
}

/// Nomes que já existem na pasta do arquivo, menos o dele, para o app escolher um que esteja livre.
#[tauri::command(async)]
pub fn vizinhos(estado: State<Estado>, id: u32) -> Resultado<Vec<String>> {
    let (c, _) = estado.caminho(id)?;
    let proprio = c.file_name().unwrap_or_default().to_owned();
    Ok(fs::read_dir(c.parent().unwrap_or(&c))?
        .flatten()
        .map(|i| i.file_name())
        .filter(|n| *n != proprio)
        .map(|n| n.to_string_lossy().into_owned())
        .collect())
}

#[tauri::command(async)]
pub fn renomear(estado: State<Estado>, id: u32, novo: String) -> Resultado<Entrada> {
    estado.renomear(id, &novo)
}

#[tauri::command(async)]
pub fn desfazer(estado: State<Estado>, entrada: u64) -> Resultado<Desfeito> {
    estado.desfazer(entrada)
}

#[tauri::command(async)]
pub fn historico(estado: State<Estado>) -> Vec<Entrada> {
    tranca(&estado.historico).recentes(200)
}

#[tauri::command(async)]
pub fn gravar_ajustes(estado: State<Estado>, ajustes: serde_json::Value) -> Resultado<()> {
    let texto = serde_json::to_string_pretty(&ajustes).unwrap_or_default();
    if !ajustes.is_object() || texto.len() > 100_000 {
        return erro("outro", "Ajustes fora do esperado. Não gravei.");
    }
    estado.trabalho.gravar("ajustes.json", &texto)
}

#[tauri::command(async)]
pub fn guardado(app: AppHandle, estado: State<Estado>) -> Tudo {
    Tudo {
        conteudo: estado.trabalho.conteudo(),
        sistema: restos::achar(&app.config().identifier),
    }
}

/// Apaga os temporários a pedido da pessoa e devolve o que não saiu, com o motivo.
#[tauri::command(async)]
pub fn esvaziar(estado: State<Estado>) -> Resultado<Vec<Ficou>> {
    if !sozinho() {
        return erro(
            "ocupado",
            "Há outra janela do Rato de Biblioteca aberta, e os temporários podem ser dela. Feche as duas, abra uma só e tente de novo.",
        );
    }
    estado.trabalho.esvaziar()
}

/// Mostra a pasta do app no Finder ou no Explorador. Não abre nenhuma outra.
#[tauri::command(async)]
pub fn abrir_pasta(estado: State<Estado>) -> Resultado<()> {
    let pasta = estado.trabalho.pasta();
    fs::create_dir_all(pasta)?;
    let programa = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "explorer.exe"
    };
    std::process::Command::new(programa).arg(pasta).spawn()?;
    Ok(())
}

/// Mostra a pasta do app já selecionada, dentro da pasta pessoal, pronta para ir à Lixeira.
#[tauri::command(async)]
pub fn mostrar_pasta(estado: State<Estado>) -> Resultado<()> {
    fs::create_dir_all(estado.trabalho.pasta())?;
    selecionar(estado.trabalho.pasta())
}

/// Mostra um arquivo da lista, já escolhido, no Finder ou no Explorador.
#[tauri::command(async)]
pub fn mostrar(estado: State<Estado>, id: u32) -> Resultado<()> {
    let (c, _) = estado.caminho(id)?;
    if !c.exists() {
        return erro("sumiu", "O arquivo não está mais nessa pasta.");
    }
    selecionar(&c)
}

fn selecionar(c: &Path) -> Resultado<()> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(c)
        .spawn()?;
    // O Explorador só entende as aspas depois da vírgula. Nome de arquivo no Windows não pode ter aspas.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", c.display()))
            .spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::Pasta;

    #[test]
    fn recebe_so_pdf_e_pergunta_das_subpastas() {
        let p = Pasta::nova("receber");
        for n in ["b.pdf", "a.PDF", "foto.jpg", "._b.pdf"] {
            p.arquivo(n, "x");
        }
        fs::create_dir_all(p.0.join("sub/mais")).unwrap();
        p.arquivo("sub/c.pdf", "x");
        p.arquivo("sub/mais/d.pdf", "x");
        let e = Estado::novo(&p.0.join("pessoal"));

        let r = e.receber(vec![p.0.clone()]);
        let nomes = |r: &Recebidos| {
            r.novos
                .iter()
                .map(|a| a.arquivo.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(nomes(&r), ["a.PDF", "b.pdf"]);
        assert_eq!(r.em_subpastas, 2);

        let r = e.receber(vec![
            p.0.join("b.pdf"),
            p.0.join("foto.jpg"),
            p.0.join("sub/c.pdf"),
        ]);
        assert_eq!(
            (nomes(&r), r.repetidos, r.outros),
            (vec!["c.pdf".into()], 1, 1)
        );
    }

    #[test]
    fn recarregar_a_tela_nao_perde_a_lista() {
        let p = Pasta::nova("recarrega");
        for n in ["a.pdf", "b.pdf", "c.pdf"] {
            p.arquivo(n, "x");
        }
        let e = Estado::novo(&p.0.join("pessoal"));
        let pedidos = vec![p.0.join("a.pdf"), p.0.join("b.pdf")];
        let id = e.comecar(pedidos.clone()).novos[0].id;
        e.receber(vec![p.0.join("c.pdf")]);
        e.renomear(id, "z.pdf").unwrap();
        let r = e.comecar(pedidos);
        let nomes: Vec<_> = r.novos.iter().map(|a| a.arquivo.as_str()).collect();
        assert_eq!((nomes, r.repetidos), (vec!["z.pdf", "b.pdf", "c.pdf"], 0));
        assert_eq!(r.novos[0].id, id);
    }

    #[test]
    fn a_lista_acompanha_o_novo_nome_e_a_volta() {
        let p = Pasta::nova("acompanha");
        p.arquivo("a.pdf", "x");
        let e = Estado::novo(&p.0.join("pessoal"));
        let id = e.receber(vec![p.0.join("a.pdf")]).novos[0].id;
        let feito = e.renomear(id, "b.pdf").unwrap();
        assert_eq!(e.caminho(id).unwrap().0, p.0.join("b.pdf"));
        assert_eq!(e.desfazer(feito.id).unwrap().arquivo, Some(id));
        assert_eq!(e.caminho(id).unwrap().0, p.0.join("a.pdf"));
        assert_eq!(e.renomear(99, "b.pdf").unwrap_err().codigo, "sumiu");
    }

    #[test]
    fn arquivo_em_tarefa_nao_muda_de_nome() {
        let p = Pasta::nova("tarefa");
        p.arquivo("a.pdf", "x");
        p.arquivo("b.pdf", "x");
        let e = Estado::novo(&p.0.join("pessoal"));
        let ids = e.receber(vec![p.0.join("a.pdf"), p.0.join("b.pdf")]).novos;
        let feito = e.renomear(ids[0].id, "z.pdf").unwrap();
        let t = e.ocupar(&p.0.join("z.pdf")).unwrap();
        assert!(e.ocupado() && e.ocupar(&p.0.join("b.pdf")).is_err());
        assert_eq!(
            e.renomear(ids[0].id, "y.pdf").unwrap_err().codigo,
            "ocupado"
        );
        assert_eq!(e.desfazer(feito.id).err().unwrap().codigo, "ocupado");
        assert!(e.renomear(ids[1].id, "c.pdf").is_ok(), "os outros, sim");
        drop(t);
        assert!(!e.ocupado() && e.desfazer(feito.id).is_ok());
    }

    #[test]
    fn abre_sem_temporarios_antigos_e_sem_mexer_no_resto() {
        let p = Pasta::nova("limpeza");
        let t = p.0.join("pessoal/Rato de Biblioteca");
        fs::create_dir_all(t.join("Temporários/sobra")).unwrap();
        p.arquivo("pessoal/Rato de Biblioteca/Temporários/sobra/x.png", "x");
        p.arquivo("pessoal/Rato de Biblioteca/Temporários/y.pdf", "x");
        p.arquivo("pessoal/Rato de Biblioteca/ajustes.json", "{}");
        Estado::novo(&p.0.join("pessoal"));
        assert_eq!(fs::read_dir(t.join("Temporários")).unwrap().count(), 0);
        assert!(t.join("ajustes.json").exists());
    }
}
