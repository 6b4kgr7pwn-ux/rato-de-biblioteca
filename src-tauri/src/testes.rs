//! Apoio aos testes: uma pasta provisória, que some sozinha, e um PDF mínimo feito à mão.

use std::fs;
use std::path::PathBuf;

pub struct Pasta(pub PathBuf);

impl Pasta {
    pub fn nova(nome: &str) -> Self {
        let p = std::env::temp_dir().join(format!("rato-teste-{}-{nome}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        Pasta(p.canonicalize().unwrap())
    }
    pub fn arquivo(&self, nome: &str, conteudo: &str) {
        fs::write(self.0.join(nome), conteudo).unwrap();
    }
    pub fn le(&self, nome: &str) -> String {
        fs::read_to_string(self.0.join(nome)).unwrap()
    }
    /// Só os PDFs, em ordem.
    pub fn nomes(&self) -> Vec<String> {
        let mut n: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .flatten()
            .map(|i| i.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".pdf"))
            .collect();
        n.sort();
        n
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn pdf(paginas: &[&str], titulo: &str, autor: &str) -> Vec<u8> {
    let utf16 = |t: &str| {
        let h: String = t.encode_utf16().map(|u| format!("{u:04X}")).collect();
        format!("<FEFF{h}>")
    };
    let filhos: Vec<String> = (0..paginas.len())
        .map(|i| format!("{} 0 R", 5 + 2 * i))
        .collect();
    let mut objetos = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        format!(
            "<</Type/Pages/Count {}/Kids[{}]>>",
            paginas.len(),
            filhos.join(" ")
        ),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_owned(),
        format!("<</Title {}/Author {}>>", utf16(titulo), utf16(autor)),
    ];
    for (i, t) in paginas.iter().enumerate() {
        objetos.push(format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F 3 0 R>>>>/Contents {} 0 R>>",
            6 + 2 * i
        ));
        let c = format!("BT /F 24 Tf 100 700 Td ({t}) Tj ET");
        objetos.push(format!("<</Length {}>>stream\n{c}\nendstream", c.len()));
    }
    montar(objetos.into_iter().map(String::into_bytes).collect())
}

/// Junta objetos já escritos num PDF. O primeiro é o catálogo, e o quarto, os metadados.
fn montar(objetos: Vec<Vec<u8>>) -> Vec<u8> {
    let (mut s, mut onde) = (b"%PDF-1.4\n".to_vec(), vec![]);
    for (i, o) in objetos.iter().enumerate() {
        onde.push(s.len());
        s.extend(format!("{} 0 obj", i + 1).bytes());
        s.extend(o);
        s.extend(b"endobj\n");
    }
    let x = s.len();
    s.extend(format!("xref\n0 {}\n0000000000 65535 f \n", onde.len() + 1).bytes());
    for o in &onde {
        s.extend(format!("{o:010} 00000 n \n").bytes());
    }
    let fim = format!(
        "trailer<</Size {}/Root 1 0 R/Info 4 0 R>>\nstartxref\n{x}\n%%EOF",
        onde.len() + 1
    );
    s.extend(fim.bytes());
    s
}

/// Um PDF só com fotos: cada página é o retrato, em tons de cinza, da mesma página do modelo.
pub fn escaneado(modelo: &std::path::Path, paginas: i32) -> Vec<u8> {
    const LARGURA: u32 = 1240;
    let filhos: Vec<String> = (0..paginas).map(|i| format!("{} 0 R", 5 + 3 * i)).collect();
    let mut objetos = vec![
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        format!("<</Type/Pages/Count {paginas}/Kids[{}]>>", filhos.join(" ")).into_bytes(),
        b"null".to_vec(),
        b"<</Title(Digitalizado)>>".to_vec(),
    ];
    for i in 0..paginas {
        let f = crate::paginas::desenhar(modelo, None, i, LARGURA, 0).unwrap();
        let altura = u32::from_le_bytes(f[4..8].try_into().unwrap());
        let cinza: Vec<u8> = f[8..].as_chunks::<4>().0.iter().map(|c| c[1]).collect();
        let n = 5 + 3 * i;
        objetos.push(format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</XObject<</I {} 0 R>>>>/Contents {} 0 R>>", n + 2, n + 1).into_bytes());
        let c = "q 595 0 0 842 0 0 cm /I Do Q";
        objetos.push(format!("<</Length {}>>stream\n{c}\nendstream", c.len()).into_bytes());
        let mut o = format!("<</Type/XObject/Subtype/Image/Width {LARGURA}/Height {altura}/ColorSpace/DeviceGray/BitsPerComponent 8/Length {}>>stream\n", cinza.len()).into_bytes();
        o.extend(cinza);
        o.extend(b"\nendstream");
        objetos.push(o);
    }
    montar(objetos)
}
