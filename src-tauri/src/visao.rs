//! O leitor de texto do próprio macOS, terceiro a olhar a página difícil, ou o único, se a pessoa preferir. Roda neste
//! computador, sem rede.
//! Só existe no Mac. Se não estiver disponível ou falhar, os outros dois leitores bastam, e a tarefa segue.

#[cfg(target_os = "macos")]
mod sistema {
    use crate::arquivos::tranca;
    use crate::leitor::{para_procurar, Figura, Palavra};
    use block2::RcBlock;
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::AnyClass;
    use objc2::AnyThread;
    use objc2_core_foundation::CFData;
    use objc2_core_graphics::{
        CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage,
    };
    use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSError, NSRange, NSString};
    use objc2_vision::{
        VNImageRequestHandler, VNRecognizeTextRequest, VNRecognizedText, VNRequest,
        VNRequestProgressProviding, VNRequestTextRecognitionLevel,
    };
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, NonNull};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    /// Ele se declara seguro de quase tudo. Com menos peso, só ganha dos outros quando eles hesitam.
    const PESO: f32 = 80.0;
    /// No modo rápido, ele nunca passa de 0,5, nem quando acerta.
    const PESO_RAPIDO: f32 = 150.0;

    /// Um para a tarefa inteira. Atende uma página por vez, para a memória não crescer.
    pub struct Visao {
        idiomas: Vec<&'static str>,
        rapido: bool,
        vez: Mutex<()>,
    }

    impl Visao {
        pub fn existe() -> bool {
            AnyClass::get(c"VNRecognizeTextRequest").is_some()
        }

        pub fn conhece(idioma: &str) -> bool {
            nome_dele(idioma).is_some()
        }

        /// Nada, se o sistema for antigo ou se nenhum dos idiomas pedidos for conhecido dele, como o latim.
        pub fn nova(idiomas: &[String], rapido: bool) -> Option<Self> {
            let idiomas: Vec<_> = idiomas.iter().filter_map(|i| nome_dele(i)).collect();
            (Self::existe() && !idiomas.is_empty()).then_some(Visao {
                idiomas,
                rapido,
                vez: Mutex::new(()),
            })
        }

        /// Palavras da página, que já deve estar em pé. Nada, se o sistema não conseguir ler ou se a tarefa parar.
        pub fn ler(&self, f: &Figura, parar: &AtomicBool) -> Option<Vec<Palavra>> {
            let _vez = tranca(&self.vez);
            if parar.load(Ordering::Relaxed) {
                return None;
            }
            autoreleasepool(|_| self.pedir(f, parar))
        }

        fn pedir(&self, f: &Figura, parar: &AtomicBool) -> Option<Vec<Palavra>> {
            let pedido = VNRecognizeTextRequest::new();
            pedido.setRecognitionLevel(if self.rapido {
                VNRequestTextRecognitionLevel::Fast
            } else {
                VNRequestTextRecognitionLevel::Accurate
            });
            pedido.setUsesLanguageCorrection(true);
            let idiomas: Vec<_> = self.idiomas.iter().map(|i| NSString::from_str(i)).collect();
            pedido.setRecognitionLanguages(&NSArray::from_retained_slice(&idiomas));
            let parar: *const AtomicBool = parar;
            let andamento = RcBlock::new(move |p: NonNull<VNRequest>, _: f64, _: *mut NSError| {
                // SEGURANÇA: o sistema só chama isto durante `performRequests`, quando o pedido e o aviso ainda vivem.
                unsafe {
                    if (*parar).load(Ordering::Relaxed) {
                        p.as_ref().cancel();
                    }
                }
            });
            let imagem = imagem(f)?;
            // SEGURANÇA: o bloco vive até o fim da função, e nenhuma opção é passada.
            let quem = unsafe {
                pedido.setProgressHandler(RcBlock::as_ptr(&andamento));
                VNImageRequestHandler::initWithCGImage_options(
                    VNImageRequestHandler::alloc(),
                    &imagem,
                    &NSDictionary::new(),
                )
            };
            let como_pedido: Retained<VNRequest> =
                Retained::into_super(Retained::into_super(pedido.clone()));
            quem.performRequests_error(&NSArray::from_retained_slice(&[como_pedido]))
                .ok()?;
            let peso = if self.rapido { PESO_RAPIDO } else { PESO };
            let mut todas = vec![];
            for linha in pedido.results()? {
                if let Some(t) = linha.topCandidates(1).firstObject() {
                    palavras(&t, peso, f.w as f32, f.h as f32, &mut todas);
                }
            }
            Some(todas)
        }
    }

    impl Drop for Visao {
        fn drop(&mut self) {
            limpar();
        }
    }

    fn nome_dele(idioma: &str) -> Option<&'static str> {
        Some(match idioma {
            "por" => "pt-BR",
            "eng" => "en-US",
            "fra" => "fr-FR",
            "spa" => "es-ES",
            "ita" => "it-IT",
            "deu" => "de-DE",
            _ => return None,
        })
    }

    fn imagem(f: &Figura) -> Option<objc2_core_foundation::CFRetained<CGImage>> {
        if f.cinza.len() != f.w * f.h {
            return None;
        }
        let dados = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(&f.cinza)))?;
        // SEGURANÇA: um byte por ponto, e o tamanho foi conferido acima.
        unsafe {
            CGImage::new(
                f.w,
                f.h,
                8,
                8,
                f.w,
                Some(&*CGColorSpace::new_device_gray()?),
                CGBitmapInfo(0),
                Some(&dados),
                null(),
                false,
                CGColorRenderingIntent::RenderingIntentDefault,
            )
        }
    }

    /// Separa a linha em palavras, cada uma com o seu lugar. O sistema mede de baixo para cima, de 0 a 1.
    fn palavras(t: &VNRecognizedText, peso: f32, w: f32, h: f32, todas: &mut Vec<Palavra>) {
        let texto = t.string().to_string();
        let certeza = t.confidence() * peso;
        // Pontos da figura: pé esquerdo, pé direito e alto esquerdo de um trecho.
        let caixa = |inicio: usize, largo: usize| {
            // SEGURANÇA: o trecho está dentro do texto, contado como o sistema conta.
            let c = unsafe { t.boundingBoxForRange_error(NSRange::new(inicio, largo)) }.ok()?;
            let (e, d, topo) = unsafe { (c.bottomLeft(), c.bottomRight(), c.topLeft()) };
            let ponto = |x: f64, y: f64| [x as f32 * w, (1.0 - y as f32) * h];
            Some((ponto(e.x, e.y), ponto(d.x, d.y), ponto(topo.x, topo.y)))
        };
        // No modo rápido, a caixa de cada palavra tem a altura das próprias letras. A da linha serve para todas.
        let Some((pe, fim, topo)) = caixa(0, texto.encode_utf16().count()) else {
            return;
        };
        let (dx, dy) = (fim[0] - pe[0], fim[1] - pe[1]);
        let largura = dx.hypot(dy).max(1.0);
        let (dx, dy) = (dx / largura, dy / largura);
        let alto = (topo[0] - pe[0]).hypot(topo[1] - pe[1]);
        // A caixa vai do alto das maiúsculas até o pé do "p". A linha de base fica um pouco acima do fundo.
        let base = |a: f32| {
            [
                pe[0] + a * dx + 0.22 * alto * dy,
                pe[1] + a * dy - 0.22 * alto * dx,
            ]
        };
        let ao_longo = |p: [f32; 2]| (p[0] - pe[0]) * dx + (p[1] - pe[1]) * dy;
        let mut achadas: Vec<(&str, f32, f32)> = vec![];
        let total = texto.encode_utf16().count() as f32;
        let mut inicio = 0;
        for pedaco in texto.split(' ') {
            let largo = pedaco.encode_utf16().count();
            if largo > 0 {
                // Se o sistema não disser onde está, vale a proporção: a palavra não se perde.
                let (a, b) = caixa(inicio, largo).map_or_else(
                    || {
                        let parte = |n: usize| n as f32 / total * largura;
                        (parte(inicio), parte(inicio + largo))
                    },
                    |(e, d, _)| (ao_longo(e), ao_longo(d)),
                );
                achadas.push((pedaco, a, b));
            }
            inicio += largo + 1;
        }
        let ultima = achadas.len();
        for (i, (pedaco, a, b)) in achadas.into_iter().enumerate() {
            todas.push(Palavra {
                texto: para_procurar(pedaco),
                fim_da_linha: i + 1 == ultima,
                de: base(a),
                ate: base(b),
                alto: 0.7 * alto,
                certeza,
            });
        }
    }

    /// Ao ler, o macOS guarda cálculos prontos numa pasta escondida com o nome do app. Nada ali vem do documento, mas
    /// o app não deixa sobras: apaga ao fim de cada tarefa, na abertura e ao fechar.
    pub fn limpar() {
        if let (Some(pasta), Some(nome)) = (
            pasta_do_sistema(),
            NSBundle::mainBundle().bundleIdentifier(),
        ) {
            limpar_em(&pasta.join(nome.to_string()));
        }
    }

    fn limpar_em(nossa: &Path) {
        for i in ["com.apple.metal", "com.apple.metalfe"] {
            let _ = std::fs::remove_dir_all(nossa.join(i));
        }
        // Só sai se tiver ficado vazia.
        let _ = std::fs::remove_dir(nossa);
    }

    /// Onde o macOS guarda os cálculos prontos de cada programa.
    pub fn pasta_do_sistema() -> Option<PathBuf> {
        let mut c = [0u8; libc::PATH_MAX as usize];
        // SEGURANÇA: o sistema escreve no máximo o tamanho informado, com zero no fim.
        let n = unsafe {
            libc::confstr(
                libc::_CS_DARWIN_USER_CACHE_DIR,
                c.as_mut_ptr().cast(),
                c.len(),
            )
        };
        let texto = CStr::from_bytes_until_nul(&c).ok()?;
        (n > 1 && n <= c.len()).then(|| OsStr::from_bytes(texto.to_bytes()).into())
    }

    #[cfg(test)]
    mod testes {
        use super::*;

        #[test]
        fn so_com_idioma_que_ele_conhece() {
            let v = |i: &[&str]| {
                Visao::nova(&i.iter().map(|s| s.to_string()).collect::<Vec<_>>(), false)
                    .map(|v| v.idiomas.clone())
            };
            assert_eq!(v(&["por", "lat", "fra"]).unwrap(), ["pt-BR", "fr-FR"]);
            assert!(v(&["lat"]).is_none());
        }

        #[test]
        fn a_limpeza_so_leva_o_que_e_do_sistema() {
            let p = std::env::temp_dir().join(format!("rato-visao-{}", std::process::id()));
            std::fs::create_dir_all(p.join("com.apple.metal/1")).unwrap();
            std::fs::write(p.join("com.apple.metal/1/x"), "x").unwrap();
            std::fs::write(p.join("outro"), "x").unwrap();
            limpar_em(&p);
            assert_eq!(std::fs::read_dir(&p).unwrap().count(), 1);
            std::fs::remove_file(p.join("outro")).unwrap();
            limpar_em(&p);
            assert!(!p.exists());
            assert!(pasta_do_sistema().unwrap().is_dir());
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod sistema {
    use crate::leitor::{Figura, Palavra};
    use std::sync::atomic::AtomicBool;

    /// Fora do Mac, este leitor não existe.
    pub enum Visao {}

    impl Visao {
        pub fn existe() -> bool {
            false
        }

        pub fn conhece(_: &str) -> bool {
            false
        }

        pub fn nova(_: &[String], _: bool) -> Option<Self> {
            None
        }

        pub fn ler(&self, _: &Figura, _: &AtomicBool) -> Option<Vec<Palavra>> {
            match *self {}
        }
    }

    pub fn limpar() {}
}

#[cfg(target_os = "macos")]
pub use sistema::pasta_do_sistema;
pub use sistema::{limpar, Visao};
