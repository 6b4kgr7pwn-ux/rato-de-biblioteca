//! A camada de texto do OCR. Olha cada página, desenha-a para o leitor e transforma o que ele leu em texto invisível, no
//! lugar exato de cada palavra. As imagens do original não são tocadas.
//!
//! Há dois modos de gravar. O normal acrescenta o texto ao fim da cópia (`acrescimo.rs`). O outro, em que o PDFium
//! escreve o arquivo inteiro de novo, serve para PDF com senha, com o índice danificado ou com um OCR antigo a trocar.

use crate::acrescimo::{Colheita, Fichas, Mudanca, MARCA};
use crate::cru::{Acesso, Caixa, Cru, Matriz, Ptr, GRUPO, IMAGEM, INVISIVEL, TEXTO};
use crate::erro::{erro, Resultado};
use crate::imagem::Pontos;
use crate::leitor::{Cores, Figura, Leitura, Palavra};
use crate::paginas::com_cru;
use std::any::Any;
use std::collections::HashSet;
use std::ffi::{c_int, c_uchar, c_ulong, c_void, CString};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::ptr::null_mut;

const DPI: f64 = 300.0;
/// Uma página enorme é desenhada com menos pontos, para não esgotar a memória. Cabe um A3 inteiro a 300 pontos.
const TETO_DE_PONTOS: f64 = 25_000_000.0;
/// Abaixo disto, o texto de uma página escaneada é só o carimbo do tribunal ou o número da folha.
const CARIMBO: usize = 400;
/// A fonte do Tesseract: um desenho só, em branco, que serve para qualquer letra.
pub static INVISIVEL_TTF: &[u8] = include_bytes!("../tesseract/invisivel.ttf");

/// Todas as letras usam o mesmo desenho, o de número 1.
pub fn mapa_da_fonte() -> Vec<u8> {
    [0u8, 1].repeat(65536)
}

/// O que há na página e o que o OCR deve fazer com ela.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Situacao {
    /// Imagem sem texto que se possa selecionar.
    SemTexto,
    /// Já passou por OCR.
    Lida,
    /// Texto de verdade, de um arquivo que nasceu no computador.
    Digital,
    Vazia,
}

pub struct Documento {
    doc: Ptr,
    fonte: Ptr,
    _acesso: Box<Acesso>,
    /// O arquivo ou os bytes de onde o PDFium lê.
    _origem: Box<dyn Any>,
}

// SEGURANÇA: todo uso dos ponteiros passa por `com_cru`, que só deixa entrar uma linha de trabalho por vez.
unsafe impl Send for Documento {}
unsafe impl Sync for Documento {}

/// A página desenhada e o que é preciso para devolver as palavras ao lugar certo.
pub struct Tela {
    pub figura: Figura,
    /// Leva de pontos da figura para pontos da página.
    para_pagina: Matriz,
    giro: i32,
    /// Tem anotações, como links e grifos, que sairiam do lugar se o conteúdo fosse endireitado.
    pub anotada: bool,
    /// Letras que já existem e ficam, em pontos da figura: o OCR não escreve por cima delas.
    pub ocupado: Vec<[f32; 4]>,
}

pub enum Olhada {
    Ler(Tela),
    Pular(Situacao),
}

unsafe extern "C" fn ler_bloco(quem: Ptr, de: c_ulong, para: *mut c_uchar, n: c_ulong) -> c_int {
    // SEGURANÇA: `quem` é o arquivo guardado no `Documento`, e o PDFium reservou `n` bytes em `para`.
    let (arquivo, destino) = unsafe {
        (
            &mut *(quem as *mut File),
            std::slice::from_raw_parts_mut(para, n as usize),
        )
    };
    #[allow(clippy::useless_conversion)] // no Windows, c_ulong tem 32 bits
    let onde = SeekFrom::Start(u64::from(de));
    (arquivo.seek(onde).is_ok() && arquivo.read_exact(destino).is_ok()) as c_int
}

/// Um PDF que só existe na memória.
struct Memoria(Vec<u8>);

unsafe extern "C" fn ler_memoria(quem: Ptr, de: c_ulong, para: *mut c_uchar, n: c_ulong) -> c_int {
    // SEGURANÇA: `quem` são os bytes guardados no `Documento`, e o PDFium reservou `n` bytes em `para`.
    let (bytes, destino) = unsafe {
        (
            &(*(quem as *const Memoria)).0,
            std::slice::from_raw_parts_mut(para, n as usize),
        )
    };
    let de = de as usize;
    match bytes.get(de..de.saturating_add(destino.len())) {
        Some(b) => {
            destino.copy_from_slice(b);
            1
        }
        None => 0,
    }
}

type Escritor<'a> = &'a mut dyn FnMut(&[u8]) -> io::Result<()>;

#[repr(C)]
struct Saida<'a> {
    versao: c_int,
    escrever: unsafe extern "C" fn(*mut Saida<'a>, *const c_void, c_ulong) -> c_int,
    para: Escritor<'a>,
    falha: Option<io::Error>,
}

unsafe extern "C" fn escrever_bloco(s: *mut Saida, dados: *const c_void, n: c_ulong) -> c_int {
    // SEGURANÇA: o PDFium devolve o mesmo ponteiro que recebeu em `salvar` e um bloco de `n` bytes.
    let (s, dados) = unsafe {
        (
            &mut *s,
            std::slice::from_raw_parts(dados as *const u8, n as usize),
        )
    };
    match (s.para)(dados) {
        Ok(()) => 1,
        Err(e) => {
            s.falha = Some(e);
            0
        }
    }
}

/// Página aberta, fechada sozinha no fim do uso.
struct Pagina<'a>(&'a Cru, Ptr);
impl Drop for Pagina<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.FPDF_ClosePage)(self.1) }
    }
}

struct Texto<'a>(&'a Cru, Ptr);
impl Drop for Texto<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.FPDFText_ClosePage)(self.1) }
    }
}

struct Letra {
    objeto: Ptr,
    invisivel: bool,
    caixa: Caixa,
}

impl<'a> Pagina<'a> {
    fn abrir(c: &'a Cru, doc: Ptr, n: i32) -> Resultado<Self> {
        let p = unsafe { (c.FPDF_LoadPage)(doc, n) };
        if p.is_null() {
            return erro(
                "corrompido",
                format!("Não consegui abrir a página {}.", n + 1),
            );
        }
        Ok(Pagina(c, p))
    }

    fn tamanho(&self) -> (f64, f64) {
        let (w, h) = unsafe {
            (
                (self.0.FPDF_GetPageWidthF)(self.1),
                (self.0.FPDF_GetPageHeightF)(self.1),
            )
        };
        (w.max(1.0) as f64, h.max(1.0) as f64)
    }

    fn objetos(&self) -> Vec<Ptr> {
        unsafe {
            (0..(self.0.FPDFPage_CountObjects)(self.1))
                .map(|i| (self.0.FPDFPage_GetObject)(self.1, i))
                .filter(|o| !o.is_null())
                .collect()
        }
    }

    /// Só as letras de verdade: sem espaços e sem o que o PDFium inventa.
    fn letras(&self) -> Vec<Letra> {
        let c = self.0;
        let mut saida = vec![];
        unsafe {
            let t = Texto(c, (c.FPDFText_LoadPage)(self.1));
            if t.1.is_null() {
                return saida;
            }
            for i in 0..(c.FPDFText_CountChars)(t.1) {
                let u = (c.FPDFText_GetUnicode)(t.1, i);
                let branco = char::from_u32(u).is_none_or(|l| l.is_whitespace() || l.is_control());
                if branco || (c.FPDFText_IsGenerated)(t.1, i) == 1 {
                    continue;
                }
                let objeto = (c.FPDFText_GetTextObject)(t.1, i);
                let mut caixa = Caixa::default();
                (c.FPDFText_GetLooseCharBox)(t.1, i, &mut caixa);
                saida.push(Letra {
                    objeto,
                    invisivel: !objeto.is_null()
                        && (c.FPDFTextObj_GetTextRenderMode)(objeto) == INVISIVEL,
                    caixa,
                });
            }
        }
        saida
    }

    /// O texto da página, palavra por palavra, em pontos dela. Serve para letras deitadas ou de cabeça para baixo.
    fn palavras(&self) -> Vec<Palavra> {
        let c = self.0;
        let mut saida: Vec<Palavra> = vec![];
        unsafe {
            let t = Texto(c, (c.FPDFText_LoadPage)(self.1));
            if t.1.is_null() {
                return saida;
            }
            let mut nova = true;
            for i in 0..(c.FPDFText_CountChars)(t.1) {
                let u = (c.FPDFText_GetUnicode)(t.1, i);
                let letra = char::from_u32(u).unwrap_or(' ');
                if letra.is_whitespace() || letra.is_control() {
                    if let Some(p) = saida.last_mut() {
                        p.fim_da_linha |= matches!(letra, '\r' | '\n');
                    }
                    nova = true;
                    continue;
                }
                let (mut x, mut y, mut caixa) = (0.0, 0.0, Caixa::default());
                if (c.FPDFText_GetCharOrigin)(t.1, i, &mut x, &mut y) == 0
                    || (c.FPDFText_GetLooseCharBox)(t.1, i, &mut caixa) == 0
                {
                    continue;
                }
                // Para onde a linha corre. Letra inclinada (itálico) não muda isso.
                let mut m = Matriz([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                (c.FPDFText_GetMatrix)(t.1, i, &mut m);
                let passo = m.0[0].hypot(m.0[1]);
                let (k, s) = if passo > 0.0 {
                    (m.0[0] / passo, m.0[1] / passo)
                } else {
                    (1.0, 0.0)
                };
                let de = [x as f32, y as f32];
                let [e, topo, d, b] = caixa.0;
                let cantos = [[e, topo], [d, topo], [e, b], [d, b]];
                // Até onde a letra vai na direção da leitura, e quanto sobe.
                let vai = |px: f32, py: f32| {
                    let v = cantos.map(|p| (p[0] - de[0]) * px + (p[1] - de[1]) * py);
                    v.into_iter().fold(0.0, f32::max)
                };
                let (largura, alto) = (vai(k, s), vai(-s, k).max(1.0));
                let ate = [de[0] + k * largura, de[1] + s * largura];
                let junto = saida.last_mut().filter(|p| {
                    // Continua de onde a anterior parou, na mesma linha.
                    let (dx, dy) = (de[0] - p.ate[0], de[1] - p.ate[1]);
                    !nova && (dx * k + dy * s).abs() < alto && (dy * k - dx * s).abs() < alto * 0.5
                });
                match junto {
                    Some(p) => {
                        p.texto.push(letra);
                        p.ate = ate;
                        p.alto = p.alto.max(alto);
                    }
                    None => saida.push(Palavra {
                        texto: letra.into(),
                        fim_da_linha: false,
                        de,
                        ate,
                        alto,
                        certeza: 100.0,
                    }),
                }
                nova = false;
            }
        }
        saida
    }

    /// Parte da página coberta por imagens, de 0 a 1.
    fn imagens(&self) -> f64 {
        let c = self.0;
        let (w, h) = self.tamanho();
        let mut area = 0.0;
        for o in self.objetos() {
            if !contem_imagem(c, o, 0) {
                continue;
            }
            let [mut l, mut b, mut r, mut t] = [0.0f32; 4];
            unsafe { (c.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut t) };
            area += (r - l).max(0.0) as f64 * (t - b).max(0.0) as f64;
        }
        (area / (w * h)).min(1.0)
    }

    fn situacao(&self, letras: &[Letra]) -> Situacao {
        let invisiveis = letras.iter().filter(|l| l.invisivel).count();
        if invisiveis > 0 {
            return Situacao::Lida;
        }
        if letras.is_empty() {
            return if self.objetos().is_empty() {
                Situacao::Vazia
            } else {
                Situacao::SemTexto
            };
        }
        if letras.len() < CARIMBO && self.imagens() >= 0.5 {
            Situacao::SemTexto
        } else {
            Situacao::Digital
        }
    }

    /// A conta que leva um ponto da figura de `w` x `h` ao lugar dele na página, já com giro e margens cortadas.
    fn para_pagina(&self, w: usize, h: usize) -> Matriz {
        let ponto = |x: c_int, y: c_int| {
            let (mut a, mut b) = (0.0, 0.0);
            unsafe {
                (self.0.FPDF_DeviceToPage)(
                    self.1, 0, 0, w as c_int, h as c_int, 0, x, y, &mut a, &mut b,
                )
            };
            [a, b]
        };
        let (o, x, y) = (ponto(0, 0), ponto(w as c_int, 0), ponto(0, h as c_int));
        let (w, h) = (w as f64, h as f64);
        Matriz([
            ((x[0] - o[0]) / w) as f32,
            ((x[1] - o[1]) / w) as f32,
            ((y[0] - o[0]) / h) as f32,
            ((y[1] - o[1]) / h) as f32,
            o[0] as f32,
            o[1] as f32,
        ])
    }

    fn desenhar(&self, w: usize, h: usize) -> Resultado<Vec<u8>> {
        self.desenhar_em(w, h, 1, false)
    }

    /// `canais`: 1 para tons de cinza, 4 para azul, verde, vermelho e um byte sem uso. `notas`: também grifos e carimbos.
    fn desenhar_em(&self, w: usize, h: usize, canais: usize, notas: bool) -> Resultado<Vec<u8>> {
        let c = self.0;
        let mut pontos = vec![255u8; w * h * canais];
        // SEGURANÇA: a figura tem w x h x canais bytes (formatos 1 e 3 do PDFium) e vive até o fim do desenho.
        unsafe {
            let b = (c.FPDFBitmap_CreateEx)(
                w as c_int,
                h as c_int,
                if canais == 1 { 1 } else { 3 },
                pontos.as_mut_ptr() as Ptr,
                (w * canais) as c_int,
            );
            if b.is_null() {
                return erro("memoria", "Faltou memória para desenhar a página.");
            }
            (c.FPDFBitmap_FillRect)(b, 0, 0, w as c_int, h as c_int, 0xFFFF_FFFF);
            let jeito = c_int::from(notas); // FPDF_ANNOT
            (c.FPDF_RenderPageBitmap)(b, self.1, 0, 0, w as c_int, h as c_int, 0, jeito);
            (c.FPDFBitmap_Destroy)(b);
        }
        Ok(pontos)
    }

    /// Objetos que só guardam texto invisível: a camada de um OCR anterior.
    fn camada_antiga(&self) -> Vec<Ptr> {
        self.objetos()
            .into_iter()
            .filter(|&o| so_invisivel(self.0, o, 0) == Some(true))
            .collect()
    }

    fn tirar(&self, objetos: &[Ptr]) -> bool {
        let c = self.0;
        let mut mudou = false;
        for &o in objetos {
            unsafe {
                if (c.FPDFPage_RemoveObject)(self.1, o) != 0 {
                    (c.FPDFPageObj_Destroy)(o);
                    mudou = true;
                }
            }
        }
        mudou && unsafe { (c.FPDFPage_GenerateContent)(self.1) } != 0
    }
}

fn filhos(c: &Cru, grupo: Ptr) -> Vec<Ptr> {
    unsafe {
        (0..(c.FPDFFormObj_CountObjects)(grupo).max(0))
            .map(|i| (c.FPDFFormObj_GetObject)(grupo, i as c_ulong))
            .filter(|o| !o.is_null())
            .collect()
    }
}

fn contem_imagem(c: &Cru, o: Ptr, fundo: u8) -> bool {
    match unsafe { (c.FPDFPageObj_GetType)(o) } {
        IMAGEM => true,
        GRUPO if fundo < 8 => filhos(c, o).iter().any(|&f| contem_imagem(c, f, fundo + 1)),
        _ => false,
    }
}

/// `None` quando não há nada dentro.
fn so_invisivel(c: &Cru, o: Ptr, fundo: u8) -> Option<bool> {
    match unsafe { (c.FPDFPageObj_GetType)(o) } {
        TEXTO => Some(unsafe { (c.FPDFTextObj_GetTextRenderMode)(o) } == INVISIVEL),
        GRUPO if fundo < 8 => filhos(c, o)
            .iter()
            .filter_map(|&f| so_invisivel(c, f, fundo + 1))
            .reduce(|a, b| a && b),
        _ => Some(false),
    }
}

/// Descreve ao leitor de PDF que código é que letra. Cada faixa fica dentro do mesmo primeiro byte, como manda a norma.
pub fn cmap() -> CString {
    let mut s = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let faixas: Vec<u32> = (0..256).collect();
    for bloco in faixas.chunks(100) {
        s += &format!("{} beginbfrange\n", bloco.len());
        for b in bloco {
            s += &format!("<{b:02X}00> <{b:02X}FF> <{b:02X}00>\n");
        }
        s += "endbfrange\n";
    }
    s += "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend";
    CString::new(s).expect("sem zeros no meio")
}

fn aplicar(Matriz([a, b, c, d, e, f]): Matriz, [x, y]: [f32; 2]) -> [f32; 2] {
    [a * x + c * y + e, b * x + d * y + f]
}

fn inversa(Matriz([a, b, c, d, e, f]): Matriz) -> Matriz {
    let k = a * d - b * c;
    Matriz([
        d / k,
        -b / k,
        -c / k,
        a / k,
        (c * f - d * e) / k,
        (b * e - a * f) / k,
    ])
}

/// Número sem zeros à toa no fim.
fn curto(v: f32, casas: usize) -> String {
    let s = format!("{v:.casas$}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0" } else { s }.to_owned()
}

impl Documento {
    pub fn abrir(caminho: &Path, senha: Option<&str>) -> Resultado<Self> {
        let arquivo = File::open(caminho)?;
        let tamanho = arquivo.metadata()?.len();
        #[allow(clippy::unnecessary_cast)] // no Windows, c_ulong tem 32 bits
        if tamanho > c_ulong::MAX as u64 {
            return erro("grande", "Este arquivo é grande demais para o app abrir.");
        }
        let mut arquivo = Box::new(arquivo);
        let acesso = Acesso {
            tamanho: tamanho as c_ulong,
            ler: ler_bloco,
            quem: &mut *arquivo as *mut File as Ptr,
        };
        Self::carregar(acesso, arquivo, senha)
    }

    pub fn da_memoria(bytes: Vec<u8>) -> Resultado<Self> {
        let mut bytes = Box::new(Memoria(bytes));
        let acesso = Acesso {
            tamanho: bytes.0.len() as c_ulong,
            ler: ler_memoria,
            quem: &mut *bytes as *mut Memoria as Ptr,
        };
        Self::carregar(acesso, bytes, None)
    }

    fn carregar(acesso: Acesso, origem: Box<dyn Any>, senha: Option<&str>) -> Resultado<Self> {
        let mut acesso = Box::new(acesso);
        let senha = senha.and_then(|s| CString::new(s).ok());
        com_cru(|c| {
            // SEGURANÇA: `acesso` e `origem` ficam no `Documento` e só são soltos depois de fechá-lo.
            let doc = unsafe {
                (c.FPDF_LoadCustomDocument)(
                    &mut *acesso,
                    senha.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
                )
            };
            if doc.is_null() {
                return match unsafe { (c.FPDF_GetLastError)() } {
                    4 => erro("senha", "Este PDF tem senha."),
                    5 => erro(
                        "protegido",
                        "Este PDF usa uma proteção que o app não sabe abrir.",
                    ),
                    _ => erro(
                        "corrompido",
                        "Não consegui ler este PDF. Ele pode estar danificado.",
                    ),
                };
            }
            Ok(Documento {
                doc,
                fonte: null_mut(),
                _acesso: acesso,
                _origem: origem,
            })
        })
    }

    pub fn paginas(&self) -> i32 {
        com_cru(|c| Ok(unsafe { (c.FPDF_GetPageCount)(self.doc) })).unwrap_or(0)
    }

    /// Campo de assinatura já preenchido. Campo vazio, à espera de assinatura, não conta.
    pub fn assinado(&self) -> bool {
        com_cru(|c| unsafe {
            Ok((0..(c.FPDF_GetSignatureCount)(self.doc)).any(|i| {
                let s = (c.FPDF_GetSignatureObject)(self.doc, i);
                !s.is_null() && (c.FPDFSignatureObj_GetContents)(s, null_mut(), 0) > 0
            }))
        })
        .unwrap_or(false)
    }

    pub fn situacao(&self, n: i32) -> Resultado<Situacao> {
        com_cru(|c| {
            let p = Pagina::abrir(c, self.doc, n)?;
            Ok(p.situacao(&p.letras()))
        })
    }

    pub fn quantas_letras(&self, n: i32) -> Resultado<usize> {
        com_cru(|c| Ok(Pagina::abrir(c, self.doc, n)?.letras().len()))
    }

    /// Decide se a página precisa de OCR e, se precisar, desenha-a. Sem `pular`, a camada de um OCR antigo é tirada antes.
    /// `ensaio` é outra abertura do mesmo arquivo, onde se prova que tirar a camada não muda o desenho.
    pub fn olhar(&self, n: i32, pular: bool, ensaio: Option<&Documento>) -> Resultado<Olhada> {
        com_cru(|c| {
            let p = Pagina::abrir(c, self.doc, n)?;
            let letras = p.letras();
            let s = p.situacao(&letras);
            if s == Situacao::Vazia || (pular && s != Situacao::SemTexto) {
                return Ok(Olhada::Pular(s));
            }
            let mut saem = HashSet::new();
            if s == Situacao::Lida {
                let antiga = p.camada_antiga();
                let Some(e) = ensaio.filter(|_| !antiga.is_empty()) else {
                    return Ok(Olhada::Pular(s));
                };
                if !e.prova(c, n)? {
                    return Ok(Olhada::Pular(s));
                }
                for &o in &antiga {
                    juntar(c, o, &mut saem);
                }
            }
            let (w, h) = p.tamanho();
            let escala = (DPI / 72.0).min((TETO_DE_PONTOS / (w * h)).sqrt());
            // Largura múltipla de 4, como o PDFium prefere.
            let (fw, fh) = (
                ((w * escala / 4.0).round().max(1.0) * 4.0) as usize,
                (h * escala).round().max(4.0) as usize,
            );
            let para_pagina = p.para_pagina(fw, fh);
            let volta = inversa(para_pagina);
            let ocupado = letras
                .iter()
                .filter(|l| !saem.contains(&l.objeto))
                .map(|l| {
                    let [e, t, d, b] = l.caixa.0;
                    let (p, q) = (aplicar(volta, [e, t]), aplicar(volta, [d, b]));
                    [
                        p[0].min(q[0]),
                        p[1].min(q[1]),
                        p[0].max(q[0]),
                        p[1].max(q[1]),
                    ]
                })
                .collect();
            Ok(Olhada::Ler(Tela {
                figura: Figura {
                    w: fw,
                    h: fh,
                    dpi: ((escala * 72.0) as u32).max(70),
                    cinza: p.desenhar(fw, fh)?,
                },
                para_pagina,
                giro: unsafe { (c.FPDFPage_GetRotation)(p.1) },
                anotada: unsafe { (c.FPDFPage_GetAnnotCount)(p.1) } > 0,
                ocupado,
            }))
        })
    }

    /// A página como se vê, com grifos e carimbos. Um byte por ponto em cinza ou três em cores.
    pub fn retrato(&self, n: i32, w: usize, h: usize, cinza: bool) -> Resultado<Pontos> {
        let canais = if cinza { 1 } else { 4 };
        let mut dados =
            com_cru(|c| Pagina::abrir(c, self.doc, n)?.desenhar_em(w, h, canais, true))?;
        if !cinza {
            dados = dados
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[2], p[1], p[0]])
                .collect();
        }
        Ok(Pontos {
            w,
            h,
            canais: canais.min(3),
            dados,
        })
    }

    /// Largura e altura da página, em pontos, como se vê: já com o giro e as margens cortadas.
    pub fn tamanho(&self, n: i32) -> Resultado<(f64, f64)> {
        com_cru(|c| Ok(Pagina::abrir(c, self.doc, n)?.tamanho()))
    }

    /// Para achatar uma página: a conta que põe a imagem no lugar e as instruções que escrevem, invisível, o texto dela.
    pub fn achatada(&self, n: i32) -> Resultado<([f32; 6], Vec<u8>)> {
        com_cru(|c| {
            let mut p = Pagina::abrir(c, self.doc, n)?;
            // O que foi preenchido num formulário também é texto da página. Isto só muda o documento aberto na memória.
            // SEGURANÇA: a página está aberta, e abre-se de novo para ver o que mudou.
            if unsafe { (c.FPDFPage_GetAnnotCount)(p.1) > 0 && (c.FPDFPage_Flatten)(p.1, 0) == 1 } {
                drop(p);
                p = Pagina::abrir(c, self.doc, n)?;
            }
            // De uma figura de 1000 x 1000 para o quadrado de lado 1 em que o PDF desenha as imagens, com a base embaixo.
            let Matriz([a, b, cc, d, e, f]) = p.para_pagina(1000, 1000);
            let k = 1000.0;
            let lugar = [a * k, b * k, -cc * k, -d * k, e + cc * k, f + d * k];
            let tela = Tela {
                figura: Figura {
                    w: 0,
                    h: 0,
                    dpi: 72,
                    cinza: vec![],
                },
                para_pagina: Matriz([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                giro: 0,
                anotada: false,
                ocupado: vec![],
            };
            let lido = Leitura {
                palavras: p.palavras(),
                ..Leitura::default()
            };
            let texto = tela.mudanca(n, &lido, false).map_or(vec![], |m| m.texto);
            Ok((lugar, texto))
        })
    }

    /// A página de novo, em cores, para a leitura das difíceis.
    pub fn cores(&self, n: i32, w: usize, h: usize) -> Resultado<Cores> {
        let pontos = com_cru(|c| Pagina::abrir(c, self.doc, n)?.desenhar_em(w, h, 4, false))?;
        let pontos = pontos.as_chunks::<4>().0;
        Ok(Cores {
            vermelho: pontos.iter().map(|p| p[2]).collect(),
            claro: pontos.iter().map(|p| p[0].max(p[1]).max(p[2])).collect(),
        })
    }

    /// Tira a camada antiga numa cópia de ensaio e compara o desenho de antes e de depois.
    fn prova(&self, c: &Cru, n: i32) -> Resultado<bool> {
        let medida = |p: &Pagina| {
            let (w, h) = p.tamanho();
            let k = 700.0 / w.max(h);
            (
                ((w * k / 4.0).ceil() * 4.0) as usize,
                (h * k).ceil() as usize,
            )
        };
        let p = Pagina::abrir(c, self.doc, n)?;
        let (w, h) = medida(&p);
        let antes = p.desenhar(w, h)?;
        if !p.tirar(&p.camada_antiga()) {
            return Ok(false);
        }
        drop(p);
        let p = Pagina::abrir(c, self.doc, n)?;
        Ok(medida(&p) == (w, h) && p.desenhar(w, h)? == antes)
    }

    /// Escreve as palavras lidas, para depois `regravar`. Devolve quantas entraram.
    pub fn escrever(&mut self, n: i32, tela: &Tela, l: &Leitura, girar: bool) -> Resultado<usize> {
        let livres = tela.livres(l);
        com_cru(|c| {
            if livres.is_empty() {
                return Ok(0); // sem nada melhor para pôr no lugar, uma camada antiga continua
            }
            let mut p = Pagina::abrir(c, self.doc, n)?;
            p.tirar(&p.camada_antiga());
            if let Some(m) = tela.endireita(l) {
                unsafe { (c.FPDFPage_TransFormWithClip)(p.1, &Matriz(m), std::ptr::null()) };
                drop(p);
                p = Pagina::abrir(c, self.doc, n)?;
            }
            if self.fonte.is_null() {
                self.fonte = carregar_fonte(c, self.doc)?;
            }
            for w in &livres {
                let Some(e) = tela.escrita(w) else { continue };
                // SEGURANÇA: o objeto passa a ser da página em `InsertObject`; antes disso, qualquer falha o destrói.
                unsafe {
                    let o = (c.FPDFPageObj_CreateTextObj)(self.doc, self.fonte, e.corpo);
                    if o.is_null()
                        || (c.FPDFText_SetCharcodes)(o, e.letras.as_ptr(), e.letras.len()) == 0
                        || (c.FPDFTextObj_SetTextRenderMode)(o, INVISIVEL) == 0
                        || (c.FPDFPageObj_SetMatrix)(o, &e.lugar) == 0
                    {
                        if !o.is_null() {
                            (c.FPDFPageObj_Destroy)(o);
                        }
                        return erro("outro", "Não consegui criar o texto da página.");
                    }
                    (c.FPDFPage_InsertObject)(p.1, o);
                }
            }
            unsafe {
                if girar && l.quartos != 0 {
                    (c.FPDFPage_SetRotation)(p.1, (tela.giro + l.quartos as c_int) % 4);
                }
                if (c.FPDFPage_GenerateContent)(p.1) == 0 {
                    return erro("outro", "Não consegui escrever o texto na página.");
                }
            }
            Ok(livres.len())
        })
    }

    /// As fichas das páginas pedidas, para `acrescimo.rs`. Marca as páginas, então esta abertura não serve para mais nada.
    /// Sem páginas, confere se o arquivo aceita acréscimos.
    pub fn colher(self, paginas: &[i32], tamanho: u64) -> Resultado<(Fichas, Vec<CaixaDeArte>)> {
        let mut artes = vec![];
        com_cru(|c| {
            for &n in paginas {
                let p = Pagina::abrir(c, self.doc, n)?;
                let mut a = [0.0f32; 4];
                let [e, b, d, t] = &mut a;
                unsafe {
                    let tinha = (c.FPDFPage_GetArtBox)(p.1, e, b, d, t) != 0;
                    artes.push(tinha.then_some(a));
                    let i = n as f32;
                    (c.FPDFPage_SetArtBox)(p.1, i, MARCA, i + 1.0, MARCA + 1.0);
                }
            }
            Ok(())
        })?;
        let mut colheita = Colheita::nova(tamanho);
        self.salvar(1, &mut |b| colheita.receber(b))?;
        Ok((colheita.terminar()?, artes))
    }

    fn salvar(&self, modo: c_ulong, para: Escritor) -> Resultado<()> {
        let mut s = Saida {
            versao: 1,
            escrever: escrever_bloco,
            para,
            falha: None,
        };
        let feito = com_cru(|c| {
            // SEGURANÇA: os dois primeiros campos de `Saida` são os que o PDFium espera, na mesma ordem.
            Ok(unsafe { (c.FPDF_SaveAsCopy)(self.doc, &mut s as *mut Saida as Ptr, modo) } != 0)
        })?;
        match s.falha.take() {
            Some(e) => Err(e.into()),
            None if !feito => erro("outro", "Não consegui gravar o resultado."),
            None => Ok(()),
        }
    }

    /// Escreve o arquivo inteiro de novo. A proteção por senha continua a mesma.
    pub fn regravar<W: Write>(&self, mut destino: W) -> Resultado<()> {
        self.salvar(2, &mut |b| destino.write_all(b))?;
        Ok(destino.flush()?)
    }
}

impl Drop for Documento {
    fn drop(&mut self) {
        let _ = com_cru(|c| {
            unsafe {
                if !self.fonte.is_null() {
                    (c.FPDFFont_Close)(self.fonte);
                }
                (c.FPDF_CloseDocument)(self.doc);
            }
            Ok(())
        });
    }
}

fn juntar(c: &Cru, o: Ptr, saem: &mut HashSet<Ptr>) {
    saem.insert(o);
    if unsafe { (c.FPDFPageObj_GetType)(o) } == GRUPO {
        filhos(c, o).into_iter().for_each(|f| juntar(c, f, saem));
    }
}

fn carregar_fonte(c: &Cru, doc: Ptr) -> Resultado<Ptr> {
    let mapa = mapa_da_fonte();
    let nomes = cmap();
    let f = unsafe {
        (c.FPDFText_LoadCidType2Font)(
            doc,
            INVISIVEL_TTF.as_ptr(),
            INVISIVEL_TTF.len() as u32,
            nomes.as_ptr(),
            mapa.as_ptr(),
            mapa.len() as u32,
        )
    };
    if f.is_null() {
        return erro("outro", "Não consegui preparar o texto invisível.");
    }
    Ok(f)
}

type CaixaDeArte = Option<[f32; 4]>;

/// Uma palavra pronta para entrar na página.
struct Escrita {
    corpo: f32,
    lugar: Matriz,
    letras: Vec<u32>,
}

impl Tela {
    fn livres<'a>(&self, l: &'a Leitura) -> Vec<&'a Palavra> {
        l.palavras
            .iter()
            .filter(|p| !self.tapa(p.de, p.ate, p.alto, l.angulo))
            .collect()
    }

    /// A conta que gira só o conteúdo, em torno do centro. A imagem continua a mesma, sem nova compressão.
    fn endireita(&self, l: &Leitura) -> Option<[f32; 6]> {
        if l.angulo == 0.0 {
            return None;
        }
        let meio = [self.figura.w as f32 / 2.0, self.figura.h as f32 / 2.0];
        let [x, y] = aplicar(self.para_pagina, meio);
        let (s, c) = l.angulo.to_radians().sin_cos();
        Some([c, -s, s, c, x - c * x - s * y, y + s * x - c * y])
    }

    fn escrita(&self, w: &Palavra) -> Option<Escrita> {
        let de = aplicar(self.para_pagina, w.de);
        let ate = aplicar(self.para_pagina, w.ate);
        let (dx, dy) = (ate[0] - de[0], ate[1] - de[1]);
        let largura = dx.hypot(dy);
        let letras = w.texto.chars().map(|l| l as u32);
        let mut letras: Vec<u32> = letras.filter(|&l| l < 0x1_0000).collect();
        if letras.is_empty() || largura <= 0.0 {
            return None;
        }
        let Matriz([a, b, ..]) = self.para_pagina;
        let corpo = ((w.alto * a.hypot(b)) * 10.0).round().max(10.0) / 10.0;
        // Cada letra da fonte invisível tem meio corpo de largura. O esticão faz a palavra ocupar o lugar dela.
        let estica = largura / (letras.len() as f32 * corpo * 0.5);
        if !w.fim_da_linha {
            letras.push(' ' as u32);
        }
        let (x, y) = (dx / largura, dy / largura);
        Some(Escrita {
            corpo,
            lugar: Matriz([x * estica, y * estica, -y, x, de[0], de[1]]),
            letras,
        })
    }

    /// O que muda na página, em instruções de PDF. `None` se não há palavra a escrever.
    pub fn mudanca(&self, indice: i32, l: &Leitura, girar: bool) -> Option<Mudanca> {
        let livres = self.livres(l);
        if livres.is_empty() {
            return None;
        }
        let mut t = String::from("q BT 3 Tr\n");
        let mut corpo = 0.0;
        for e in livres.iter().filter_map(|w| self.escrita(w)) {
            if e.corpo != corpo {
                corpo = e.corpo;
                t += &format!("/RatoOCR {corpo} Tf\n");
            }
            let [a, b, c, d, x, y] = e.lugar.0;
            for v in [a, b, c, d] {
                t += &curto(v, 4);
                t.push(' ');
            }
            t += &format!("{} {} Tm<", curto(x, 2), curto(y, 2));
            for l in e.letras {
                t += &format!("{l:04X}");
            }
            t += ">Tj\n";
        }
        t += "ET Q\n";
        Some(Mudanca {
            indice,
            texto: t.into_bytes(),
            endireita: self.endireita(l),
            giro: (girar && l.quartos != 0).then(|| (self.giro + l.quartos as i32) % 4 * 90),
            arte: None,
        })
    }

    /// A palavra cai em cima de texto que já existe, como o carimbo do PJe na margem?
    fn tapa(&self, de: [f32; 2], ate: [f32; 2], alto: f32, angulo: f32) -> bool {
        if self.ocupado.is_empty() {
            return false;
        }
        let (dx, dy) = (ate[0] - de[0], ate[1] - de[1]);
        let l = dx.hypot(dy).max(1.0);
        let (cx, cy) = (self.figura.w as f32 / 2.0, self.figura.h as f32 / 2.0);
        let (s, c) = angulo.to_radians().sin_cos();
        let dentro = [0.2, 0.5, 0.8].iter().filter(|&&k| {
            // Meia altura acima da linha de base, e de volta à página ainda torta.
            let x = de[0] + dx * k + dy / l * alto * 0.35 - cx;
            let y = de[1] + dy * k - dx / l * alto * 0.35 - cy;
            let (x, y) = (cx + x * c + y * s, cy - x * s + y * c);
            self.ocupado
                .iter()
                .any(|o| x >= o[0] - 2.0 && x <= o[2] + 2.0 && y >= o[1] && y <= o[3])
        });
        dentro.count() >= 2
    }
}
