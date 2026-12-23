//! O que o próprio sistema cria para o app fora da pasta `~/Rato de Biblioteca`. Achado na etapa 5, com o app em uso:
//! no Mac, as preferências da janela de escolher arquivos e a pasta de cálculos do leitor de texto; no Windows, nada,
//! porque os arquivos da janela foram trazidos para `Temporários`. O resto da lista fica de vigia, para a aba Info
//! dizer a verdade se um dia aparecer.

use crate::trabalho::tamanho;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Serialize)]
pub struct Resto {
    caminho: String,
    bytes: u64,
    /// O app apaga sozinho, ao fechar.
    some: bool,
    /// Relatório que o sistema escreve quando um programa trava.
    queda: bool,
}

/// Nome do programa por dentro, o que o sistema usa nos relatórios de queda.
const PROGRAMA: &str = "rato-de-biblioteca";

struct Lugares {
    /// Encurta os caminhos na tela: a pasta pessoal vira `~`, como o Finder entende.
    pessoal: Option<PathBuf>,
    somem: Vec<PathBuf>,
    ficam: Vec<PathBuf>,
    quedas: Vec<PathBuf>,
}

impl Lugares {
    fn achar(&self) -> Vec<Resto> {
        let mut r = vec![];
        let mut junta = |p: &Path, some, queda| {
            if fs::symlink_metadata(p).is_ok() {
                let curto = self.pessoal.as_ref().and_then(|c| p.strip_prefix(c).ok());
                r.push(Resto {
                    caminho: curto.map_or_else(
                        || p.display().to_string(),
                        |c| Path::new("~").join(c).display().to_string(),
                    ),
                    bytes: tamanho(p),
                    some,
                    queda,
                });
            }
        };
        self.somem.iter().for_each(|p| junta(p, true, false));
        self.ficam.iter().for_each(|p| junta(p, false, false));
        for pasta in &self.quedas {
            for i in fs::read_dir(pasta).into_iter().flatten().flatten() {
                if i.file_name().to_string_lossy().starts_with(PROGRAMA) {
                    junta(&i.path(), false, true);
                }
            }
        }
        r
    }
}

#[cfg(target_os = "macos")]
mod sistema {
    use super::*;
    use objc2_core_foundation::{CFPreferencesAppSynchronize, CFString};
    use objc2_foundation::NSHomeDirectory;

    fn preferencias(biblioteca: &Path, id: &str) -> PathBuf {
        biblioteca.join(format!("Preferences/{id}.plist"))
    }

    pub(super) fn lugares(pessoal: PathBuf, calculos: Option<PathBuf>, id: &str) -> Lugares {
        let b = pessoal.join("Library");
        Lugares {
            somem: std::iter::once(preferencias(&b, id))
                .chain(calculos.map(|c| c.join(id)))
                .collect(),
            ficam: [
                format!("Caches/{id}"),
                format!("WebKit/{id}"),
                format!("HTTPStorages/{id}"),
                format!("HTTPStorages/{id}.binarycookies"),
                format!("Application Support/{id}"),
                format!("Saved Application State/{id}.savedState"),
            ]
            .map(|c| b.join(c))
            .into(),
            quedas: vec![
                b.join("Logs/DiagnosticReports"),
                b.join("Application Support/CrashReporter"),
            ],
            pessoal: Some(pessoal),
        }
    }

    /// A pasta pessoal como o sistema a conhece, que é onde ele grava.
    fn pessoal() -> PathBuf {
        PathBuf::from(NSHomeDirectory().to_string())
    }

    pub fn achar(id: &str) -> Vec<Resto> {
        lugares(pessoal(), crate::visao::pasta_do_sistema(), id).achar()
    }

    /// O macOS guarda o tamanho e a última pasta da janela de escolher arquivos. Apagar a chave deixaria um arquivo
    /// vazio para trás; por isso o que sai é o arquivo, depois de o sistema terminar de escrever.
    pub fn limpar(id: &str) {
        let p = preferencias(&pessoal().join("Library"), id);
        if p.exists() {
            CFPreferencesAppSynchronize(&CFString::from_str(id));
            let _ = fs::remove_file(p);
        }
        crate::visao::limpar();
    }
}

#[cfg(windows)]
mod sistema {
    use super::*;

    pub fn achar(id: &str) -> Vec<Resto> {
        let de = |v: &str| std::env::var_os(v).map(PathBuf::from);
        let (local, movel) = (de("LOCALAPPDATA"), de("APPDATA"));
        Lugares {
            // O Explorador não entende `~`: aqui os caminhos vão inteiros.
            pessoal: None,
            somem: vec![],
            ficam: [&local, &movel]
                .into_iter()
                .flatten()
                .map(|p| p.join(id))
                .collect(),
            quedas: local.iter().map(|p| p.join("CrashDumps")).collect(),
        }
        .achar()
    }

    pub fn limpar(_: &str) {}
}

pub use sistema::{achar, limpar};

#[cfg(all(test, target_os = "macos"))]
mod testes {
    use super::*;
    use crate::testes::Pasta;

    #[test]
    fn mostra_so_o_que_existe_com_o_caminho_exato() {
        let p = Pasta::nova("restos");
        let id = "br.ratodebiblioteca.exemplo";
        let l = || sistema::lugares(p.0.clone(), Some(p.0.join("C")), id).achar();
        assert_eq!(l(), []);
        for c in ["Preferences", "WebKit", "Logs/DiagnosticReports"] {
            fs::create_dir_all(p.0.join("Library").join(c)).unwrap();
        }
        p.arquivo(&format!("Library/Preferences/{id}.plist"), "123");
        p.arquivo("Library/Preferences/br.ratodebiblioteca.outro.plist", "x");
        p.arquivo(
            "Library/Logs/DiagnosticReports/rato-de-biblioteca-2026.ips",
            "1",
        );
        p.arquivo("Library/Logs/DiagnosticReports/outro-2026.ips", "1");
        fs::create_dir_all(p.0.join("C").join(id).join("com.apple.metalfe")).unwrap();
        let achados: Vec<_> = l()
            .into_iter()
            .map(|r| (r.caminho, r.bytes, r.some, r.queda))
            .collect();
        assert_eq!(
            achados,
            [
                (format!("~/Library/Preferences/{id}.plist"), 3, true, false),
                (format!("~/C/{id}"), 0, true, false),
                (
                    "~/Library/Logs/DiagnosticReports/rato-de-biblioteca-2026.ips".into(),
                    1,
                    false,
                    true
                ),
            ]
        );
    }
}
