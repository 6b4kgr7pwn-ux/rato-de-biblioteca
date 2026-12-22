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
    let (mut s, mut onde) = (String::from("%PDF-1.4\n"), vec![]);
    for (i, o) in objetos.iter().enumerate() {
        onde.push(s.len());
        s += &format!("{} 0 obj{o}endobj\n", i + 1);
    }
    let x = s.len();
    s += &format!("xref\n0 {}\n0000000000 65535 f \n", onde.len() + 1);
    for o in &onde {
        s += &format!("{o:010} 00000 n \n");
    }
    s += &format!(
        "trailer<</Size {}/Root 1 0 R/Info 4 0 R>>\nstartxref\n{x}\n%%EOF",
        onde.len() + 1
    );
    s.into_bytes()
}
