//! A pasta do próprio app, `~/Rato de Biblioteca`: ajustes, histórico e temporários. Tudo o que ele guarda fica aqui.

use crate::erro::{erro, Resultado};
use serde::Serialize;
use std::fs;
use std::io::{self, Write};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};

pub const TEMPORARIOS: &str = "Temporários";
/// No Windows, os arquivos que o sistema cria para a janela ficam em `Temporários/janela-<número>`.
const JANELA: &str = "janela-";

#[derive(Clone)]
pub struct Trabalho {
    pasta: PathBuf,
    /// Muitos podem usar os temporários ao mesmo tempo, mas ninguém enquanto eles são esvaziados.
    uso: Arc<RwLock<()>>,
}

/// A pasta de temporários nas mãos de quem trabalha nela. Enquanto isto existir, ela não é esvaziada.
pub struct Temporarios<'a> {
    pasta: PathBuf,
    _uso: RwLockReadGuard<'a, ()>,
}
impl Deref for Temporarios<'_> {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.pasta
    }
}

#[derive(Serialize)]
pub struct Guardado {
    nome: String,
    bytes: u64,
}

#[derive(Serialize)]
pub struct Conteudo {
    pasta: String,
    itens: Vec<Guardado>,
    /// Quantos itens há em Temporários e o tamanho deles, sem contar os da janela.
    temporarios: (usize, u64),
    /// Tamanho do que o Windows guarda para a janela. No Mac não existe.
    janela: Option<u64>,
}

/// Um arquivo que não foi possível apagar.
#[derive(Debug, Serialize)]
pub struct Ficou {
    pub nome: String,
    pub porque: String,
}

impl Trabalho {
    pub fn em(pessoal: &Path) -> Self {
        Trabalho {
            pasta: pessoal.join("Rato de Biblioteca"),
            uso: Arc::default(),
        }
    }

    pub fn pasta(&self) -> &Path {
        &self.pasta
    }

    pub fn temporarios(&self) -> Temporarios<'_> {
        Temporarios {
            pasta: self.pasta.join(TEMPORARIOS),
            _uso: self.uso.read().unwrap_or_else(PoisonError::into_inner),
        }
    }

    /// Onde o Windows guarda os arquivos desta janela. Cada abertura tem a sua pasta, e a seguinte apaga as antigas.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn janela(&self) -> PathBuf {
        let nome = format!("{JANELA}{}", std::process::id());
        self.pasta.join(TEMPORARIOS).join(nome)
    }

    pub fn ler(&self, nome: &str) -> Option<String> {
        fs::read_to_string(self.pasta.join(nome)).ok()
    }

    /// Escreve primeiro em Temporários e só depois troca. Se faltar luz no meio, o arquivo antigo continua inteiro.
    pub fn gravar(&self, nome: &str, texto: &str) -> Resultado<()> {
        let temporarios = self.temporarios();
        fs::create_dir_all(&*temporarios)?;
        let provisorio = temporarios.join(nome);
        let feito = (|| {
            let mut f = fs::File::create(&provisorio)?;
            f.write_all(texto.as_bytes())?;
            f.sync_all()?;
            drop(f);
            fs::rename(&provisorio, self.pasta.join(nome))
        })();
        if feito.is_err() {
            let _ = fs::remove_file(&provisorio);
        }
        Ok(feito?)
    }

    /// Guarda de lado um arquivo que não se consegue mais ler, em vez de apagá-lo.
    pub fn separar_danificado(&self, nome: &str) {
        let _ = fs::rename(
            self.pasta.join(nome),
            self.pasta.join(format!("danificado-{nome}")),
        );
    }

    /// Apaga tudo o que há em Temporários, menos o que esta janela está usando, e diz o que ficou e por quê.
    /// Roda também na abertura do app, para o que sobrou de uma queda no meio de uma tarefa.
    pub fn esvaziar(&self) -> Resultado<Vec<Ficou>> {
        let Ok(_so_eu) = self.uso.try_write() else {
            return erro(
                "ocupado",
                "O app está usando os temporários agora. Espere terminar e tente de novo.",
            );
        };
        let (pasta, minha) = (self.pasta.join(TEMPORARIOS), self.janela());
        let mut ficou = vec![];
        if pasta.exists() {
            apagar_dentro(&pasta, &pasta, &minha, &mut ficou);
        }
        Ok(ficou)
    }

    pub fn conteudo(&self) -> Conteudo {
        let mut itens: Vec<Guardado> = fs::read_dir(&self.pasta)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|i| {
                let m = i.metadata().ok().filter(|m| m.is_file())?;
                let nome = i.file_name().to_string_lossy().into_owned();
                (!nome.starts_with('.')).then_some(Guardado {
                    nome,
                    bytes: m.len(),
                })
            })
            .collect();
        itens.sort_by(|a, b| a.nome.cmp(&b.nome));
        let (mut temporarios, mut janela) = ((0, 0), None);
        for i in fs::read_dir(self.pasta.join(TEMPORARIOS))
            .into_iter()
            .flatten()
            .flatten()
        {
            let nome = i.file_name().to_string_lossy().into_owned();
            if nome.starts_with(JANELA) {
                *janela.get_or_insert(0) += tamanho(&i.path());
            } else if !nome.starts_with('.') {
                temporarios.0 += 1;
                temporarios.1 += tamanho(&i.path());
            }
        }
        Conteudo {
            pasta: self.pasta.to_string_lossy().into_owned(),
            itens,
            temporarios,
            janela,
        }
    }
}

/// Bytes de um arquivo, ou de tudo o que há numa pasta. Não segue atalhos.
pub fn tamanho(p: &Path) -> u64 {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|i| tamanho(&i.path()))
            .sum(),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

/// Esvazia uma pasta, item por item, para poder dizer exatamente qual resistiu. Devolve se ela ficou vazia.
fn apagar_dentro(pasta: &Path, base: &Path, menos: &Path, ficou: &mut Vec<Ficou>) -> bool {
    let nota = |p: &Path, e: io::Error| Ficou {
        nome: p.strip_prefix(base).unwrap_or(p).display().to_string(),
        porque: motivo(&e),
    };
    let itens = match fs::read_dir(pasta) {
        Ok(i) => i,
        Err(e) => {
            ficou.push(nota(pasta, e));
            return false;
        }
    };
    let mut vazia = true;
    for item in itens.flatten() {
        let p = item.path();
        if p == menos {
            vazia = false;
            continue;
        }
        // `file_type` não segue atalhos: um atalho é apagado como atalho, e o que ele aponta fica intacto.
        let feito = if item.file_type().is_ok_and(|t| t.is_dir()) {
            if !apagar_dentro(&p, base, menos, ficou) {
                vazia = false;
                continue;
            }
            fs::remove_dir(&p)
        } else {
            // No Windows, o atalho para uma pasta só sai como pasta.
            fs::remove_file(&p).or_else(|e| fs::remove_dir(&p).map_err(|_| e))
        };
        match feito {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                vazia = false;
                ficou.push(nota(&p, e));
            }
            _ => {}
        }
    }
    vazia
}

fn motivo(e: &io::Error) -> String {
    match (e.raw_os_error(), e.kind()) {
        (Some(32 | 33), _) if cfg!(windows) => "está aberto em outro programa".into(),
        (_, io::ErrorKind::PermissionDenied) => "está bloqueado ou protegido".into(),
        _ => format!("o sistema recusou ({e})"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::Pasta;

    fn com(nome: &str, arquivos: &[&str]) -> (Pasta, Trabalho, PathBuf) {
        let p = Pasta::nova(nome);
        let t = Trabalho::em(&p.0);
        let temp = t.pasta().join(TEMPORARIOS);
        for a in arquivos {
            let c = temp.join(a);
            fs::create_dir_all(c.parent().unwrap()).unwrap();
            fs::write(c, "12345").unwrap();
        }
        (p, t, temp)
    }

    #[test]
    fn esvazia_e_mede() {
        let (p, t, temp) = com(
            "esvazia",
            &["a.pdf", "sub/b.pdf", "sub/c/d.pdf", ".DS_Store"],
        );
        assert_eq!(t.conteudo().temporarios, (2, 15));
        p.arquivo("fora.pdf", "x");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&p.0, temp.join("atalho")).unwrap();
        assert!(t.esvaziar().unwrap().is_empty());
        assert_eq!(fs::read_dir(&temp).unwrap().count(), 0);
        assert_eq!(
            p.le("fora.pdf"),
            "x",
            "o atalho saiu, e o que ele apontava, não"
        );
        assert_eq!(t.conteudo().temporarios, (0, 0));
    }

    #[test]
    fn sem_a_pasta_nao_ha_o_que_esvaziar() {
        let (_p, t, temp) = com("sem-pasta", &[]);
        assert!(t.esvaziar().unwrap().is_empty() && !temp.exists());
    }

    #[test]
    fn diz_o_que_ficou_e_por_que() {
        let (_p, t, temp) = com("ficou", &["a.pdf", "preso/b.pdf", "z.pdf"]);
        let preso = temp.join("preso");
        #[cfg(unix)]
        let solta = {
            use std::os::unix::fs::PermissionsExt;
            let muda = |m| fs::set_permissions(&preso, fs::Permissions::from_mode(m)).unwrap();
            muda(0o555);
            move || muda(0o755)
        };
        #[cfg(windows)]
        let solta = {
            use std::os::windows::fs::OpenOptionsExt;
            let mut o = fs::OpenOptions::new();
            let aberto = o.read(true).share_mode(0).open(preso.join("b.pdf"));
            let aberto = aberto.unwrap();
            move || drop(aberto)
        };
        let ficou = t.esvaziar().unwrap();
        solta();
        let nome = Path::new("preso").join("b.pdf").display().to_string();
        assert_eq!(ficou.len(), 1, "{ficou:?}");
        assert_eq!(ficou[0].nome, nome);
        let porque = if cfg!(windows) {
            "está aberto em outro programa"
        } else {
            "está bloqueado ou protegido"
        };
        assert_eq!(ficou[0].porque, porque);
        assert!(!temp.join("a.pdf").exists() && !temp.join("z.pdf").exists());
        assert!(t.esvaziar().unwrap().is_empty() && !temp.join("preso").exists());
    }

    #[test]
    fn nao_esvazia_enquanto_alguem_usa() {
        let (_p, t, temp) = com("em-uso", &["a.pdf"]);
        let uso = t.temporarios();
        assert_eq!(t.esvaziar().unwrap_err().codigo, "ocupado");
        assert!(temp.join("a.pdf").exists());
        t.gravar("ajustes.json", "{}").unwrap();
        drop(uso);
        assert!(t.esvaziar().unwrap().is_empty() && !temp.join("a.pdf").exists());
        assert_eq!(t.ler("ajustes.json").as_deref(), Some("{}"));
    }

    #[test]
    fn a_janela_aberta_fica_e_as_antigas_saem() {
        let minha = format!("{JANELA}{}/x", std::process::id());
        let (_p, t, temp) = com("janela", &["janela-1/a/b", &minha]);
        assert_eq!(
            (t.conteudo().temporarios, t.conteudo().janela),
            ((0, 0), Some(10))
        );
        assert!(t.esvaziar().unwrap().is_empty());
        assert!(temp.join(&minha).exists() && !temp.join("janela-1").exists());
    }
}
