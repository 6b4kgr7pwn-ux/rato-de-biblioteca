//! Erros que chegam à tela: um código, para a interface decidir o que oferecer, e uma frase em português.

use serde::Serialize;
use std::io;

#[derive(Debug, Serialize)]
pub struct Erro {
    pub codigo: &'static str,
    pub texto: String,
}

pub type Resultado<T> = Result<T, Erro>;

pub fn erro<T>(codigo: &'static str, texto: impl Into<String>) -> Resultado<T> {
    Err(Erro {
        codigo,
        texto: texto.into(),
    })
}

impl From<io::Error> for Erro {
    fn from(e: io::Error) -> Self {
        let (codigo, texto) = match e.kind() {
            io::ErrorKind::NotFound => (
                "sumiu",
                "O arquivo não está mais onde estava. Ele pode ter sido movido, renomeado ou apagado.".into(),
            ),
            io::ErrorKind::PermissionDenied if cfg!(target_os = "macos") => (
                "acesso",
                "O macOS não deixou mexer nessa pasta. Abra Ajustes do Sistema, Privacidade e Segurança, Arquivos e Pastas, e ligue o acesso do Rato de Biblioteca.".into(),
            ),
            io::ErrorKind::PermissionDenied => (
                "acesso",
                "O Windows não deixou mexer nesse arquivo. Ele pode estar aberto em outro programa ou protegido.".into(),
            ),
            io::ErrorKind::AlreadyExists => (
                "existe",
                "Já existe um arquivo com esse nome na pasta. Nada foi alterado.".into(),
            ),
            // Só interno: `acrescimo.rs` não aceitou o arquivo, e `ocr.rs` tenta de outro modo.
            io::ErrorKind::InvalidData => ("formato", format!("O arquivo tem um formato inesperado: {e}")),
            io::ErrorKind::StorageFull => ("disco", "O disco está cheio. Nada foi alterado.".into()),
            _ => ("outro", format!("O sistema recusou a operação: {e}")),
        };
        Erro { codigo, texto }
    }
}
