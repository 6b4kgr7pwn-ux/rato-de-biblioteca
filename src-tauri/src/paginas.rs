//! Leitura de PDF pelo PDFium: número de páginas, metadados, desenho e texto da página. Só lê, nunca grava.

use crate::cru::Cru;
use crate::erro::{erro, Erro, Resultado};
use pdfium_render::prelude::*;
use serde::Serialize;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Serialize)]
pub struct Detalhes {
    pub paginas: i32,
    pub titulo: String,
    pub autor: String,
}

/// Uma palavra, com a posição em frações da página (0 a 1), a partir do canto de cima, à esquerda.
#[derive(Serialize, Debug)]
pub struct Palavra {
    pub t: String,
    /// Número da linha. Palavras da mesma linha têm o mesmo.
    pub l: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Onde está a biblioteca: dentro do pacote do app ou, no desenvolvimento, na pasta do projeto.
fn biblioteca() -> PathBuf {
    let nome = Pdfium::pdfium_platform_library_name();
    let pasta = std::env::current_exe()
        .ok()
        .and_then(|e| e.canonicalize().ok())
        .and_then(|e| e.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let no_pacote = if cfg!(target_os = "macos") {
        pasta.join("../Frameworks").join(&nome)
    } else {
        pasta.join(&nome)
    };
    #[cfg(debug_assertions)]
    if !no_pacote.exists() {
        return Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("pdfium")
            .join(nome);
    }
    no_pacote
}

/// O mesmo PDFium, pelas funções diretas, para a camada de OCR. Também um pedido de cada vez.
pub fn com_cru<T>(faz: impl FnOnce(&Cru) -> Resultado<T>) -> Resultado<T> {
    static CRU: OnceLock<Result<Cru, String>> = OnceLock::new();
    com_pdfium(
        |_| match CRU.get_or_init(|| Cru::abrir(&biblioteca()).map_err(|e| e.to_string())) {
            Ok(c) => faz(c),
            Err(e) => {
                eprintln!("PDFium sem as funções do OCR: {e}");
                erro(
                    "pdfium",
                    "O app está incompleto: falta a peça que grava o PDF. Instale-o de novo.",
                )
            }
        },
    )
}

/// O PDFium não aceita dois pedidos ao mesmo tempo, então todos passam por aqui, um de cada vez.
fn com_pdfium<T>(faz: impl FnOnce(&Pdfium) -> Resultado<T>) -> Resultado<T> {
    static PDFIUM: OnceLock<Result<Mutex<Pdfium>, String>> = OnceLock::new();
    let pronto = PDFIUM.get_or_init(|| {
        Pdfium::bind_to_library(biblioteca())
            .map(|b| Mutex::new(Pdfium::new(b)))
            .map_err(|e| e.to_string())
    });
    match pronto {
        Ok(p) => faz(&p.lock().unwrap_or_else(|e| e.into_inner())),
        Err(e) => {
            eprintln!("PDFium não abriu: {e}");
            erro(
                "pdfium",
                "O app está incompleto: falta a peça que desenha as páginas. Instale-o de novo. Renomear continua possível.",
            )
        }
    }
}

impl From<PdfiumError> for Erro {
    fn from(e: PdfiumError) -> Self {
        match e {
            PdfiumError::IoError(e) => e.into(),
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => Erro {
                codigo: "senha",
                texto: "Este PDF tem senha.".into(),
            },
            PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::SecurityError) => Erro {
                codigo: "protegido",
                texto: "Este PDF usa uma proteção que o app não sabe abrir. Renomear continua possível.".into(),
            },
            _ => Erro {
                codigo: "corrompido",
                texto: "Não consegui ler este PDF. Ele pode estar danificado. Renomear continua possível.".into(),
            },
        }
    }
}

fn abrir<T>(
    caminho: &Path,
    senha: Option<&str>,
    faz: impl FnOnce(&PdfDocument) -> Resultado<T>,
) -> Resultado<T> {
    com_pdfium(|p| {
        // O arquivo é aberto a cada pedido e logo fechado, para nunca ficar preso enquanto a pessoa preenche a ficha.
        let doc = p.load_pdf_from_reader(File::open(caminho)?, senha)?;
        faz(&doc)
    })
}

pub fn detalhes(caminho: &Path, senha: Option<&str>) -> Resultado<Detalhes> {
    abrir(caminho, senha, |doc| {
        let campo = |c| {
            doc.metadata()
                .get(c)
                .map(|v| v.value().replace('\0', "").trim().to_owned())
                .unwrap_or_default()
        };
        Ok(Detalhes {
            paginas: doc.pages().len(),
            titulo: campo(PdfDocumentMetadataTagType::Title),
            autor: campo(PdfDocumentMetadataTagType::Author),
        })
    })
}

/// Desenha a página para caber em `largura` x `altura` pontos de tela. Altura zero: só a largura conta.
/// Devolve largura e altura (4 bytes cada, do menor para o maior) e depois as cores, 4 bytes por ponto.
pub fn desenhar(
    caminho: &Path,
    senha: Option<&str>,
    pagina: i32,
    largura: u32,
    altura: u32,
) -> Resultado<Vec<u8>> {
    abrir(caminho, senha, |doc| {
        let p = doc.pages().get(pagina)?;
        let (pw, ph) = (p.width().value.max(1.0), p.height().value.max(1.0));
        let mut escala = largura.clamp(50, 3000) as f32 / pw;
        if altura > 0 {
            escala = escala.min(altura.clamp(50, 3000) as f32 / ph);
        }
        // Teto de 12 milhões de pontos, para uma página enorme não esgotar a memória.
        escala = escala.min((12_000_000.0 / (pw * ph)).sqrt());
        let (w, h) = (
            (pw * escala).round().max(1.0) as i32,
            (ph * escala).round().max(1.0) as i32,
        );
        let figura = p.render_with_config(&PdfRenderConfig::new().set_fixed_size(w, h))?;
        let cores = figura.as_rgba_bytes();
        let mut saida = Vec::with_capacity(cores.len() + 8);
        saida.extend((figura.width() as u32).to_le_bytes());
        saida.extend((figura.height() as u32).to_le_bytes());
        saida.extend(cores);
        Ok(saida)
    })
}

pub fn texto(caminho: &Path, senha: Option<&str>, pagina: i32) -> Resultado<Vec<Palavra>> {
    abrir(caminho, senha, |doc| palavras(&doc.pages().get(pagina)?))
}

/// O texto de várias páginas seguidas, com a proporção entre altura e largura de cada uma.
pub fn textos(
    caminho: &Path,
    senha: Option<&str>,
    paginas: std::ops::Range<i32>,
) -> Resultado<Vec<(f32, Vec<Palavra>)>> {
    abrir(caminho, senha, |doc| {
        paginas
            .map(|n| {
                let p = doc.pages().get(n)?;
                Ok((p.height().value / p.width().value.max(1.0), palavras(&p)?))
            })
            .collect()
    })
}

fn palavras(p: &PdfPage) -> Resultado<Vec<Palavra>> {
    {
        let texto = p.text()?;
        // A conta é feita numa página imaginária de 10.000 pontos de lado, que já considera giro e margens cortadas.
        const LADO: i32 = 10_000;
        let conta = PdfRenderConfig::new().set_fixed_size(LADO, LADO);
        let lugar = |c: &PdfPageTextChar| {
            let r = c.loose_bounds().ok()?;
            let a = p.points_to_pixels(r.left(), r.top(), &conta).ok()?;
            let b = p.points_to_pixels(r.right(), r.bottom(), &conta).ok()?;
            let f = |v: i32| v as f32 / LADO as f32;
            Some([
                f(a.0.min(b.0)),
                f(a.1.min(b.1)),
                f(a.0.max(b.0)),
                f(a.1.max(b.1)),
            ])
        };
        let mut palavras: Vec<Palavra> = vec![];
        let (mut linha, mut nova) = (0, true);
        let mut antes = [0.0_f32; 4];
        for c in texto.chars().iter() {
            let Some(letra) = c.unicode_char() else {
                continue;
            };
            if letra == '\r' || letra == '\n' {
                linha += 1;
                nova = true;
                continue;
            }
            if letra.is_whitespace() {
                nova = true;
                continue;
            }
            let Some(n) = lugar(&c).filter(|n| n[2] > n[0] && n[3] > n[1]) else {
                // Hífen de fim de linha e outros sinais sem lugar próprio ficam com a palavra anterior.
                if let Some(p) = palavras.last_mut().filter(|_| !nova) {
                    p.t.push(letra);
                }
                continue;
            };
            let (meio, alto) = ((n[1] + n[3]) / 2.0, antes[3] - antes[1]);
            // Outra linha, volta para trás ou outra coluna, sem que o PDF tenha avisado.
            if !palavras.is_empty()
                && (meio < antes[1]
                    || meio > antes[3]
                    || n[0] < antes[2] - alto
                    || n[0] > antes[2] + 2.0 * alto)
            {
                linha += 1;
                nova = true;
            }
            antes = n;
            match palavras.last_mut().filter(|_| !nova) {
                Some(p) => {
                    let (x1, y1) = ((p.x + p.w).max(n[2]), (p.y + p.h).max(n[3]));
                    (p.x, p.y) = (p.x.min(n[0]), p.y.min(n[1]));
                    (p.w, p.h) = (x1 - p.x, y1 - p.y);
                    p.t.push(letra);
                }
                None => palavras.push(Palavra {
                    t: letra.into(),
                    l: linha,
                    x: n[0],
                    y: n[1],
                    w: n[2] - n[0],
                    h: n[3] - n[1],
                }),
            }
            nova = false;
        }
        Ok(palavras)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::{pdf, Pasta};

    #[test]
    fn le_desenha_e_acha_o_texto() {
        let p = Pasta::nova("paginas");
        let a = p.0.join("ação ἀρχή.pdf");
        std::fs::write(
            &a,
            pdf(
                &["QUEIJO", "Segunda pagina"],
                "Queijo e obrigação",
                "Ulpiano Roedor",
            ),
        )
        .unwrap();
        let d = detalhes(&a, None).unwrap();
        assert_eq!(
            (d.paginas, d.titulo.as_str(), d.autor.as_str()),
            (2, "Queijo e obrigação", "Ulpiano Roedor")
        );

        let f = desenhar(&a, None, 0, 300, 0).unwrap();
        let n = |i: usize| u32::from_le_bytes(f[i..i + 4].try_into().unwrap());
        assert_eq!((n(0), n(4)), (300, 425), "A4 em pé");
        assert_eq!(f.len(), 8 + 300 * 425 * 4);
        assert!(f[8..].chunks(4).any(|c| c[0] < 90), "há letras escuras");
        assert_eq!(&f[8..12], [255, 255, 255, 255], "fundo branco");
        let f = desenhar(&a, None, 0, 300, 200).unwrap();
        assert_eq!(
            u32::from_le_bytes(f[4..8].try_into().unwrap()),
            200,
            "cabe na altura"
        );

        let t = texto(&a, None, 0).unwrap();
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(t[0].t, "QUEIJO");
        // Escrito a 100 pontos da esquerda e 700 da base, numa folha de 595 x 842.
        assert!((t[0].x - 100.0 / 595.0).abs() < 0.01, "{t:?}");
        assert!(
            t[0].y < 142.0 / 842.0 && t[0].y + t[0].h > 142.0 / 842.0,
            "{t:?}"
        );
        let t = texto(&a, None, 1).unwrap();
        assert_eq!(
            t.iter().map(|p| (p.t.as_str(), p.l)).collect::<Vec<_>>(),
            [("Segunda", 0), ("pagina", 0)]
        );
        assert!(t[1].x > t[0].x + t[0].w);
        assert!(texto(&a, None, 2).is_err());
    }

    #[test]
    fn explica_o_que_nao_consegue_abrir() {
        let p = Pasta::nova("ruins");
        p.arquivo("lixo.pdf", "isto não é um PDF");
        p.arquivo("vazio.pdf", "");
        for (nome, codigo) in [
            ("lixo.pdf", "corrompido"),
            ("vazio.pdf", "corrompido"),
            ("nada.pdf", "sumiu"),
        ] {
            assert_eq!(
                detalhes(&p.0.join(nome), None).err().unwrap().codigo,
                codigo,
                "{nome}"
            );
        }
    }
}
