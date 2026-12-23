//! As funções do PDFium que a camada de OCR usa e que a biblioteca `pdfium-render` não oferece por inteiro.
//! É a mesma biblioteca dinâmica, já aberta e iniciada por `paginas.rs`. Só se usa com a trava de lá.
#![allow(non_snake_case)]

use std::ffi::{c_char, c_double, c_float, c_int, c_uchar, c_uint, c_ulong, c_void};
use std::path::Path;

pub type Ptr = *mut c_void;

/// a b c d e f, como no PDF: x' = a·x + c·y + e, y' = b·x + d·y + f.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Matriz(pub [c_float; 6]);

/// Esquerda, topo, direita, base.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Caixa(pub [c_float; 4]);

#[repr(C)]
pub struct Acesso {
    pub tamanho: c_ulong,
    pub ler: unsafe extern "C" fn(Ptr, c_ulong, *mut c_uchar, c_ulong) -> c_int,
    pub quem: Ptr,
}

macro_rules! funcoes {
    ($($nome:ident($($a:ty),*) $(-> $r:ty)?;)*) => {
        pub struct Cru { $(pub $nome: unsafe extern "C" fn($($a),*) $(-> $r)?,)* _aberta: libloading::Library }
        impl Cru {
            pub fn abrir(onde: &Path) -> Result<Self, libloading::Error> {
                // SEGURANÇA: as assinaturas abaixo são as dos cabeçalhos do PDFium 8179, a versão fixada em scripts/pdfium.mjs.
                unsafe {
                    let l = libloading::Library::new(onde)?;
                    Ok(Cru { $($nome: *l.get(concat!(stringify!($nome), "\0").as_bytes())?,)* _aberta: l })
                }
            }
        }
    };
}

funcoes! {
    FPDF_LoadCustomDocument(*mut Acesso, *const c_char) -> Ptr;
    FPDF_CloseDocument(Ptr);
    FPDF_GetLastError() -> c_ulong;
    FPDF_GetPageCount(Ptr) -> c_int;
    FPDF_SaveAsCopy(Ptr, Ptr, c_ulong) -> c_int;
    FPDF_GetSignatureCount(Ptr) -> c_int;
    FPDF_GetSignatureObject(Ptr, c_int) -> Ptr;
    FPDFSignatureObj_GetContents(Ptr, Ptr, c_ulong) -> c_ulong;
    FPDF_LoadPage(Ptr, c_int) -> Ptr;
    FPDF_ClosePage(Ptr);
    FPDF_GetPageWidthF(Ptr) -> c_float;
    FPDF_GetPageHeightF(Ptr) -> c_float;
    FPDFPage_GetRotation(Ptr) -> c_int;
    FPDFPage_SetRotation(Ptr, c_int);
    FPDFPage_GetAnnotCount(Ptr) -> c_int;
    FPDFPage_Flatten(Ptr, c_int) -> c_int;
    FPDFPage_GetArtBox(Ptr, *mut c_float, *mut c_float, *mut c_float, *mut c_float) -> c_int;
    FPDFPage_SetArtBox(Ptr, c_float, c_float, c_float, c_float);
    FPDFPage_CountObjects(Ptr) -> c_int;
    FPDFPage_GetObject(Ptr, c_int) -> Ptr;
    FPDFPage_InsertObject(Ptr, Ptr);
    FPDFPage_RemoveObject(Ptr, Ptr) -> c_int;
    FPDFPage_GenerateContent(Ptr) -> c_int;
    FPDFPage_TransFormWithClip(Ptr, *const Matriz, *const Caixa) -> c_int;
    FPDFPageObj_GetType(Ptr) -> c_int;
    FPDFPageObj_GetBounds(Ptr, *mut c_float, *mut c_float, *mut c_float, *mut c_float) -> c_int;
    FPDFPageObj_SetMatrix(Ptr, *const Matriz) -> c_int;
    FPDFPageObj_Destroy(Ptr);
    FPDFPageObj_CreateTextObj(Ptr, Ptr, c_float) -> Ptr;
    FPDFFormObj_CountObjects(Ptr) -> c_int;
    FPDFFormObj_GetObject(Ptr, c_ulong) -> Ptr;
    FPDFText_LoadCidType2Font(Ptr, *const u8, u32, *const c_char, *const u8, u32) -> Ptr;
    FPDFFont_Close(Ptr);
    FPDFText_SetCharcodes(Ptr, *const c_uint, usize) -> c_int;
    FPDFTextObj_GetTextRenderMode(Ptr) -> c_int;
    FPDFTextObj_SetTextRenderMode(Ptr, c_int) -> c_int;
    FPDFText_LoadPage(Ptr) -> Ptr;
    FPDFText_ClosePage(Ptr);
    FPDFText_CountChars(Ptr) -> c_int;
    FPDFText_GetUnicode(Ptr, c_int) -> c_uint;
    FPDFText_IsGenerated(Ptr, c_int) -> c_int;
    FPDFText_GetTextObject(Ptr, c_int) -> Ptr;
    FPDFText_GetLooseCharBox(Ptr, c_int, *mut Caixa) -> c_int;
    FPDFText_GetCharOrigin(Ptr, c_int, *mut c_double, *mut c_double) -> c_int;
    FPDFText_GetMatrix(Ptr, c_int, *mut Matriz) -> c_int;
    FPDF_DeviceToPage(Ptr, c_int, c_int, c_int, c_int, c_int, c_int, c_int, *mut c_double, *mut c_double) -> c_int;
    FPDFBitmap_CreateEx(c_int, c_int, c_int, Ptr, c_int) -> Ptr;
    FPDFBitmap_FillRect(Ptr, c_int, c_int, c_int, c_int, c_ulong) -> c_int;
    FPDFBitmap_Destroy(Ptr);
    FPDF_RenderPageBitmap(Ptr, Ptr, c_int, c_int, c_int, c_int, c_int, c_int);
}

pub const TEXTO: c_int = 1;
pub const IMAGEM: c_int = 3;
pub const GRUPO: c_int = 5;
pub const INVISIVEL: c_int = 3;
