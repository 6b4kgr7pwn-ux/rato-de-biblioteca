//! Quem lê as páginas. No automático, o Tesseract lê tudo e os outros ajudam nas páginas difíceis.
//! Se a pessoa preferir, um leitor só faz o serviço todo.

use crate::erro::{erro, Resultado};
use crate::leitor::{versao, IDIOMAS};
use crate::lupa::Lupa;
use crate::visao::Visao;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Quem {
    #[default]
    Auto,
    Tesseract,
    Paddle,
    VisionFast,
    VisionAccurate,
}

/// Uma linha da chave que aparece na tela.
#[derive(Serialize)]
pub struct Escolha {
    id: Quem,
    nome: String,
    /// Os idiomas que ele conhece.
    idiomas: Vec<&'static str>,
}

/// Os leitores que existem neste computador, na ordem em que aparecem na tela.
pub fn escolhas() -> Vec<Escolha> {
    let so = |conhece: fn(&str) -> bool| IDIOMAS.into_iter().filter(|i| conhece(i)).collect();
    let nova = |id, nome: &str, idiomas| Escolha {
        id,
        nome: nome.to_owned(),
        idiomas,
    };
    let mut v = vec![
        nova(Quem::Auto, "Auto", IDIOMAS.to_vec()),
        nova(
            Quem::Tesseract,
            &format!("Tesseract OCR {}", versao()),
            IDIOMAS.to_vec(),
        ),
        nova(Quem::Paddle, "PaddleOCR (PP-OCRv5)", so(Lupa::conhece)),
    ];
    if Visao::existe() {
        for (id, nome) in [
            (Quem::VisionFast, "Vision Text Recognition - Fast"),
            (Quem::VisionAccurate, "Vision Text Recognition - Accurate"),
        ] {
            v.push(nova(id, nome, so(Visao::conhece)));
        }
    }
    v
}

/// Os leitores de uma tarefa, além do Tesseract.
#[derive(Default)]
pub struct Equipe {
    pub lupa: Option<Lupa>,
    pub visao: Option<Visao>,
    /// As palavras vêm só do leitor acima. O Tesseract apenas ajuda a pôr a página em pé.
    pub sozinho: bool,
}

impl Equipe {
    pub fn nova(quem: Quem, idiomas: &[String], nucleos: usize) -> Resultado<Self> {
        let mut e = Equipe::default();
        match quem {
            Quem::Tesseract => {}
            // A lupa só ocupa memória se aparecer uma página difícil.
            Quem::Auto if idiomas.iter().all(|i| Lupa::conhece(i)) => {
                e.lupa = Some(Lupa::nova(nucleos));
                e.visao = Visao::nova(idiomas, false);
            }
            Quem::Auto => {}
            Quem::Paddle => {
                e.sozinho = true;
                e.lupa = idiomas
                    .iter()
                    .any(|i| Lupa::conhece(i))
                    .then(|| Lupa::nova(nucleos));
            }
            Quem::VisionFast | Quem::VisionAccurate => {
                if !Visao::existe() {
                    return erro("leitor", "Este leitor só existe no Mac. Escolha outro.");
                }
                e.sozinho = true;
                e.visao = Visao::nova(idiomas, quem == Quem::VisionFast);
            }
        }
        if e.sozinho && e.lupa.is_none() && e.visao.is_none() {
            return erro(
                "idioma",
                "O leitor escolhido não conhece os idiomas marcados. Use o Auto.",
            );
        }
        Ok(e)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn monta(quem: Quem, idiomas: &[&str]) -> Resultado<(bool, bool, bool)> {
        let i: Vec<_> = idiomas.iter().map(|i| i.to_string()).collect();
        Equipe::nova(quem, &i, 1).map(|e| (e.lupa.is_some(), e.visao.is_some(), e.sozinho))
    }

    #[test]
    fn cada_escolha_chama_so_quem_deve() {
        let mac = cfg!(target_os = "macos");
        assert_eq!(monta(Quem::Auto, &["por"]).unwrap(), (true, mac, false));
        // Grego e francês antigo são só do Tesseract. No automático, os outros nem entram.
        let grego = monta(Quem::Auto, &["por", "grc"]).unwrap();
        assert_eq!(grego, (false, false, false));
        let so = monta(Quem::Tesseract, &["por"]).unwrap();
        assert_eq!(so, (false, false, false));
        let paddle = monta(Quem::Paddle, &["por", "grc"]).unwrap();
        assert_eq!(paddle, (true, false, true));
        assert_eq!(monta(Quem::Paddle, &["grc"]).unwrap_err().codigo, "idioma");
        for q in [Quem::VisionFast, Quem::VisionAccurate] {
            if mac {
                assert_eq!(monta(q, &["por"]).unwrap(), (false, true, true));
                assert_eq!(monta(q, &["lat"]).unwrap_err().codigo, "idioma");
            } else {
                assert_eq!(monta(q, &["por"]).unwrap_err().codigo, "leitor");
            }
        }
    }

    #[test]
    fn a_tela_recebe_nomes_e_idiomas() {
        let v = serde_json::to_value(escolhas()).unwrap();
        let ids: Vec<_> = v.as_array().unwrap().iter().map(|e| &e["id"]).collect();
        let todos = [
            "auto",
            "tesseract",
            "paddle",
            "vision-fast",
            "vision-accurate",
        ];
        let quantos = if cfg!(target_os = "macos") { 5 } else { 3 };
        assert_eq!(ids, todos[..quantos]);
        assert_eq!(v[1]["nome"], "Tesseract OCR 5.5.6");
        assert_eq!(v[2]["idiomas"].as_array().unwrap().len(), 7);
        for id in todos {
            assert!(serde_json::from_value::<Quem>(id.into()).is_ok());
        }
    }
}
