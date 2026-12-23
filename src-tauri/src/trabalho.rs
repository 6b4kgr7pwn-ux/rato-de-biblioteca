//! A pasta do próprio app, `~/Rato de Biblioteca`: ajustes, histórico e temporários. Tudo o que ele guarda fica aqui.

use crate::erro::Resultado;
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const TEMPORARIOS: &str = "Temporários";

#[derive(Clone)]
pub struct Trabalho(PathBuf);

#[derive(Serialize)]
pub struct Guardado {
    nome: String,
    bytes: u64,
}

#[derive(Serialize)]
pub struct Conteudo {
    pasta: String,
    itens: Vec<Guardado>,
    temporarios: usize,
}

impl Trabalho {
    pub fn em(pessoal: &Path) -> Self {
        Trabalho(pessoal.join("Rato de Biblioteca"))
    }

    pub fn pasta(&self) -> &Path {
        &self.0
    }

    pub fn temporarios(&self) -> PathBuf {
        self.0.join(TEMPORARIOS)
    }

    pub fn ler(&self, nome: &str) -> Option<String> {
        fs::read_to_string(self.0.join(nome)).ok()
    }

    /// Escreve primeiro em Temporários e só depois troca. Se faltar luz no meio, o arquivo antigo continua inteiro.
    pub fn gravar(&self, nome: &str, texto: &str) -> Resultado<()> {
        fs::create_dir_all(self.temporarios())?;
        let provisorio = self.temporarios().join(nome);
        let feito = (|| {
            let mut f = fs::File::create(&provisorio)?;
            f.write_all(texto.as_bytes())?;
            f.sync_all()?;
            drop(f);
            fs::rename(&provisorio, self.0.join(nome))
        })();
        if feito.is_err() {
            let _ = fs::remove_file(&provisorio);
        }
        Ok(feito?)
    }

    /// Guarda de lado um arquivo que não se consegue mais ler, em vez de apagá-lo.
    pub fn separar_danificado(&self, nome: &str) {
        let _ = fs::rename(self.0.join(nome), self.0.join(format!("danificado-{nome}")));
    }

    /// Na abertura do app: o que sobrou de uma queda no meio de uma tarefa é apagado. Só dentro de Temporários.
    pub fn limpar_temporarios(&self) {
        let Ok(itens) = fs::read_dir(self.temporarios()) else {
            return;
        };
        for item in itens.flatten() {
            // `file_type` não segue atalhos: um atalho é apagado como atalho, e o que ele aponta fica intacto.
            let _ = match item.file_type() {
                Ok(t) if t.is_dir() => fs::remove_dir_all(item.path()),
                _ => fs::remove_file(item.path()),
            };
        }
    }

    pub fn conteudo(&self) -> Conteudo {
        let mut itens: Vec<Guardado> = fs::read_dir(&self.0)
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
        Conteudo {
            pasta: self.0.to_string_lossy().into_owned(),
            itens,
            temporarios: fs::read_dir(self.temporarios()).map_or(0, |d| d.count()),
        }
    }
}
