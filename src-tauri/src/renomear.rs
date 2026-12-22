//! Renomear e desfazer. Duas garantias: nunca substituir um arquivo que já existe, e gravar no histórico antes de agir.

use crate::erro::{erro, Resultado};
use crate::trabalho::Trabalho;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const ARQUIVO: &str = "historico.json";
const LIMITE: usize = 1000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entrada {
    pub id: u64,
    /// Segundos desde 1970.
    pub quando: u64,
    pub pasta: PathBuf,
    pub de: String,
    pub para: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Livro {
    versao: u32,
    itens: Vec<Entrada>,
}

pub struct Historico {
    trabalho: Trabalho,
    livro: Livro,
}

impl Historico {
    pub fn abrir(trabalho: Trabalho) -> Self {
        let livro = match trabalho.ler(ARQUIVO) {
            None => Livro::default(),
            Some(texto) => serde_json::from_str(&texto).unwrap_or_else(|_| {
                trabalho.separar_danificado(ARQUIVO);
                Livro::default()
            }),
        };
        Historico { trabalho, livro }
    }

    fn gravar(&self) -> Resultado<()> {
        let texto = serde_json::to_string_pretty(&self.livro).expect("histórico sempre vira JSON");
        self.trabalho.gravar(ARQUIVO, &texto)
    }

    /// Da mais recente para a mais antiga.
    pub fn recentes(&self, quantas: usize) -> Vec<Entrada> {
        self.livro
            .itens
            .iter()
            .rev()
            .take(quantas)
            .cloned()
            .collect()
    }

    pub fn renomear(&mut self, atual: &Path, novo: &str) -> Resultado<Entrada> {
        conferir_nome(novo)?;
        let (Some(pasta), Some(de)) = (atual.parent(), atual.file_name()) else {
            return erro("outro", "Caminho sem pasta ou sem nome.");
        };
        fs::symlink_metadata(atual)?;
        let quando = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let entrada = Entrada {
            id: self.livro.itens.iter().map(|e| e.id).max().unwrap_or(0) + 1,
            quando,
            pasta: pasta.to_path_buf(),
            de: de.to_string_lossy().into_owned(),
            para: novo.to_owned(),
        };
        self.livro.versao = 1;
        self.livro.itens.push(entrada.clone());
        let sobra = self.livro.itens.len().saturating_sub(LIMITE);
        let antigas: Vec<Entrada> = self.livro.itens.drain(..sobra).collect();
        // Sem histórico gravado não há como desfazer, então também não se renomeia.
        let feito = self
            .gravar()
            .and_then(|()| Ok(mover_sem_substituir(atual, &pasta.join(novo))?));
        if let Err(e) = feito {
            self.livro.itens.pop();
            self.livro.itens.splice(0..0, antigas);
            let _ = self.gravar();
            return Err(e);
        }
        Ok(entrada)
    }

    pub fn desfazer(&mut self, id: u64) -> Resultado<Entrada> {
        let Some(i) = self.livro.itens.iter().position(|e| e.id == id) else {
            return erro("outro", "Essa renomeação não está mais no histórico.");
        };
        let e = self.livro.itens[i].clone();
        let (atual, antigo) = (e.pasta.join(&e.para), e.pasta.join(&e.de));
        if let Err(falha) = fs::symlink_metadata(&atual) {
            if falha.kind() != io::ErrorKind::NotFound {
                return Err(falha.into());
            }
            if fs::symlink_metadata(&antigo).is_ok() {
                self.livro.itens.remove(i);
                self.gravar()?;
                return erro(
                    "ja",
                    format!("O arquivo já está com o nome antigo: {}", e.de),
                );
            }
            return erro(
                "mudou",
                format!("Não achei “{}” na pasta onde ele estava. O arquivo mudou de lugar ou de nome, então não mexi em nada.", e.para),
            );
        }
        mover_sem_substituir(&atual, &antigo)?;
        self.livro.itens.remove(i);
        // O arquivo já voltou. Se a gravação falhar, a próxima tentativa percebe isso e limpa a entrada.
        let _ = self.gravar();
        Ok(e)
    }
}

/// Última barreira, do lado que mexe no disco. O motor em `abnt.js` já entrega o nome limpo.
fn conferir_nome(nome: &str) -> Resultado<()> {
    let ruim = |c: char| c.is_control() || "\"*:<>?/\\|".contains(c);
    let base = nome.strip_suffix(".pdf").unwrap_or("");
    if base.is_empty()
        || nome.contains(ruim)
        || nome.starts_with(['.', ' '])
        || base.ends_with(['.', ' '])
        || nome.len() > 255
    {
        return erro(
            "nome",
            "Esse nome não é aceito pelo OneDrive ou pelo Windows.",
        );
    }
    Ok(())
}

/// Mudar só maiúsculas ou só a forma do acento é o mesmo arquivo, e o sistema acharia que o destino já existe.
fn mesmo_arquivo(de: &Path, para: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::MetadataExt;
        let (Ok(a), Ok(b)) = (fs::symlink_metadata(de), fs::symlink_metadata(para)) else {
            return false;
        };
        // Dois nomes diferentes na listagem da pasta seriam dois arquivos ligados, e não um só.
        let nomes = fs::read_dir(para.parent().unwrap_or(para)).map_or(2, |d| {
            d.flatten()
                .filter(|i| i.metadata().is_ok_and(|m| m.ino() == a.ino()))
                .count()
        });
        (a.dev(), a.ino()) == (b.dev(), b.ino()) && nomes == 1
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (de, para);
        false // o Windows já resolve isso sozinho
    }
}

/// Renomeia numa operação só do sistema, que falha se o destino existir.
pub fn mover_sem_substituir(de: &Path, para: &Path) -> io::Result<()> {
    if mesmo_arquivo(de, para) {
        return fs::rename(de, para);
    }
    sistema::mover(de, para)
}

/// Para discos que não têm a operação exclusiva, como pendrive em exFAT: reserva o nome com um arquivo vazio, que só
/// nasce se o nome estiver livre, e troca esse vazio pelo arquivo de verdade.
#[cfg_attr(windows, allow(dead_code))]
fn mover_reservando(de: &Path, para: &Path) -> io::Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(para)?;
    fs::rename(de, para).inspect_err(|_| {
        let _ = fs::remove_file(para);
    })
}

#[cfg(target_os = "macos")]
mod sistema {
    use super::*;
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    pub fn mover(de: &Path, para: &Path) -> io::Result<()> {
        let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::from);
        let (a, b) = (c(de)?, c(para)?);
        // SEGURANÇA: as duas cadeias terminam em zero e vivem até o fim da chamada.
        if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        match e.raw_os_error() {
            Some(libc::ENOTSUP | libc::EINVAL) => mover_reservando(de, para),
            _ => Err(e),
        }
    }
}

#[cfg(windows)]
mod sistema {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    /// O prefixo `\\?\` libera caminhos com mais de 260 caracteres.
    fn largo(p: &Path) -> Vec<u16> {
        let t: Vec<u16> = p.as_os_str().encode_wide().collect();
        let (barras, verbatim): (Vec<u16>, Vec<u16>) = (
            r"\\".encode_utf16().collect(),
            r"\\?\".encode_utf16().collect(),
        );
        let inicio: Vec<u16> = if t.starts_with(&verbatim) {
            vec![]
        } else if t.starts_with(&barras) {
            return r"\\?\UNC\"
                .encode_utf16()
                .chain(t[2..].iter().copied())
                .chain([0])
                .collect();
        } else {
            verbatim
        };
        inicio.into_iter().chain(t).chain([0]).collect()
    }

    pub fn mover(de: &Path, para: &Path) -> io::Result<()> {
        let (a, b) = (
            largo(&std::path::absolute(de)?),
            largo(&std::path::absolute(para)?),
        );
        // SEGURANÇA: as duas cadeias terminam em zero e vivem até o fim da chamada. Sem opções, ela não substitui.
        if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod sistema {
    pub use super::mover_reservando as mover;
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::Pasta;

    fn historico(p: &Pasta) -> Historico {
        Historico::abrir(Trabalho::em(&p.0.join("pessoal")))
    }

    #[test]
    fn renomeia_e_desfaz_vinte_mesmo_depois_de_fechar() {
        let p = Pasta::nova("vinte");
        let mut h = historico(&p);
        for i in 0..20 {
            p.arquivo(&format!("scan_{i:02}.pdf"), &format!("conteúdo {i}"));
            let e = h
                .renomear(
                    &p.0.join(format!("scan_{i:02}.pdf")),
                    &format!("ROEDOR, Ulpiano. Obrigação n. {i}, 1995.pdf"),
                )
                .unwrap();
            assert_eq!(e.id, i + 1);
        }
        assert_eq!(p.nomes().len(), 20);
        assert!(p.nomes().iter().all(|n| n.starts_with("ROEDOR")));

        // Outro `Historico`, lido do disco: é o que acontece quando o app reabre.
        let mut h = historico(&p);
        for e in h.recentes(100) {
            h.desfazer(e.id).unwrap();
        }
        assert_eq!(
            p.nomes(),
            (0..20)
                .map(|i| format!("scan_{i:02}.pdf"))
                .collect::<Vec<_>>()
        );
        for i in 0..20 {
            assert_eq!(
                p.le(&format!("scan_{i:02}.pdf")),
                format!("conteúdo {i}"),
                "o conteúdo não muda"
            );
        }
        assert!(historico(&p).recentes(100).is_empty());
    }

    #[test]
    fn nunca_substitui() {
        let p = Pasta::nova("substitui");
        p.arquivo("a.pdf", "a");
        p.arquivo("b.pdf", "b");
        let mut h = historico(&p);
        assert_eq!(
            h.renomear(&p.0.join("a.pdf"), "b.pdf").unwrap_err().codigo,
            "existe"
        );
        assert!(
            h.recentes(9).is_empty(),
            "o que não aconteceu sai do histórico"
        );
        assert_eq!((p.le("a.pdf"), p.le("b.pdf")), ("a".into(), "b".into()));

        // Ao desfazer também: se alguém ocupou o nome antigo, nada é perdido.
        let e = h.renomear(&p.0.join("a.pdf"), "c.pdf").unwrap();
        p.arquivo("a.pdf", "intruso");
        assert_eq!(h.desfazer(e.id).unwrap_err().codigo, "existe");
        assert_eq!(
            (p.le("a.pdf"), p.le("c.pdf")),
            ("intruso".into(), "a".into())
        );
        assert_eq!(h.recentes(9).len(), 1, "continua podendo desfazer depois");
    }

    #[test]
    fn reserva_do_nome_tambem_nao_substitui() {
        let p = Pasta::nova("reserva");
        p.arquivo("a.pdf", "a");
        p.arquivo("b.pdf", "b");
        assert!(mover_reservando(&p.0.join("a.pdf"), &p.0.join("b.pdf")).is_err());
        assert_eq!((p.le("a.pdf"), p.le("b.pdf")), ("a".into(), "b".into()));
        mover_reservando(&p.0.join("a.pdf"), &p.0.join("c.pdf")).unwrap();
        assert_eq!(p.le("c.pdf"), "a");
        assert!(mover_reservando(&p.0.join("nada.pdf"), &p.0.join("d.pdf")).is_err());
        assert_eq!(p.nomes(), ["b.pdf", "c.pdf"], "a reserva não vira lixo");
    }

    #[test]
    fn muda_so_maiusculas_ou_so_o_acento() {
        let p = Pasta::nova("caixa");
        p.arquivo("roedor.pdf", "x");
        let mut h = historico(&p);
        h.renomear(&p.0.join("roedor.pdf"), "ROEDOR.pdf").unwrap();
        assert_eq!(p.nomes(), ["ROEDOR.pdf"]);
        p.arquivo("ac\u{327}a\u{303}o.pdf", "y");
        h.renomear(&p.0.join("ac\u{327}a\u{303}o.pdf"), "ação.pdf")
            .unwrap();
        assert_eq!(p.le("ação.pdf"), "y");
    }

    #[test]
    fn arquivo_que_mudou_de_lugar() {
        let p = Pasta::nova("mudou");
        p.arquivo("a.pdf", "a");
        let mut h = historico(&p);
        let e = h.renomear(&p.0.join("a.pdf"), "b.pdf").unwrap();
        fs::rename(p.0.join("b.pdf"), p.0.join("outro.pdf")).unwrap();
        assert_eq!(h.desfazer(e.id).unwrap_err().codigo, "mudou");
        fs::rename(p.0.join("outro.pdf"), p.0.join("a.pdf")).unwrap();
        assert_eq!(h.desfazer(e.id).unwrap_err().codigo, "ja");
        assert!(h.recentes(9).is_empty());
    }

    #[test]
    fn nomes_perigosos_sao_recusados() {
        let p = Pasta::nova("nomes");
        p.arquivo("a.pdf", "a");
        let mut h = historico(&p);
        for n in [
            "../b.pdf",
            "sub/b.pdf",
            "b\\c.pdf",
            "a:b.pdf",
            ".pdf",
            ".oculto.pdf",
            "b.exe",
            "b .pdf",
            "b..pdf",
            "",
        ] {
            assert_eq!(
                h.renomear(&p.0.join("a.pdf"), n).unwrap_err().codigo,
                "nome",
                "{n}"
            );
        }
        assert_eq!(p.nomes(), ["a.pdf"]);
    }

    #[test]
    fn historico_guarda_mil_e_sobrevive_a_arquivo_danificado() {
        let p = Pasta::nova("mil");
        p.arquivo("a.pdf", "a");
        let mut h = historico(&p);
        h.livro.itens = (1..=1000)
            .map(|id| Entrada {
                id,
                quando: 0,
                pasta: p.0.clone(),
                de: "x.pdf".into(),
                para: "y.pdf".into(),
            })
            .collect();
        h.renomear(&p.0.join("a.pdf"), "b.pdf").unwrap();
        assert_eq!((h.livro.itens.len(), h.livro.itens[0].id), (1000, 2));

        let t = Trabalho::em(&p.0.join("pessoal"));
        fs::write(t.pasta().join(ARQUIVO), "{ quebrado").unwrap();
        assert!(Historico::abrir(t.clone()).recentes(9).is_empty());
        assert_eq!(t.ler("danificado-historico.json").unwrap(), "{ quebrado");
    }
}
