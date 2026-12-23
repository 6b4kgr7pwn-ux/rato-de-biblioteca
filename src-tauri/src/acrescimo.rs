//! Acrescenta texto ao fim de um PDF sem reescrever nada do que já estava nele, como a norma prevê: o original fica
//! inteiro, byte por byte, no começo da cópia, e o que vem depois são só as peças novas e um índice que as inclui.
//!
//! O PDFium também sabe gravar, mas carrega o documento todo na memória a cada página, repete as imagens e fecha mal o
//! índice dos PDFs mais novos. Aqui ele só diz como é a ficha de cada página (`Colheita`), e as peças são escritas
//! diretamente (`Acrescimo`).

use std::collections::HashMap;
use std::io::{self, Write};

/// Marca posta na ficha de uma página, numa abertura descartável, para achá-la no meio das outras.
pub const MARCA: f32 = -7777.0;
/// Nome da fonte invisível dentro de cada página.
const FONTE: &str = "RatoOCR";

#[derive(Clone, Copy, PartialEq)]
enum Etapa {
    /// Os primeiros bytes são o próprio original.
    Original(u64),
    Objetos,
    Conteudo(usize),
    /// Conteúdo sem tamanho declarado: vai até a marca de fim.
    ConteudoAteMarca,
    Fim,
    Indice,
}

const FIM_DE_CONTEUDO: &[u8] = b"\r\nendstream\r\nendobj\r\n";
const FIM_DE_OBJETO: &[u8] = b"\r\nendobj\r\n";

fn dado(texto: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, texto.to_owned())
}

fn branco(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}

/// Começo e fim da próxima peça: um valor simples, ou uma lista ou dicionário inteiros. `None` se ela não acaba em `b`.
fn peca(b: &[u8], mut i: usize) -> Option<(usize, usize)> {
    while branco(*b.get(i)?) {
        i += 1;
    }
    let de = i;
    match b[i] {
        b'(' => {
            let mut fundo = 0;
            loop {
                match *b.get(i)? {
                    b'\\' => i += 1,
                    b'(' => fundo += 1,
                    b')' => fundo -= 1,
                    _ => {}
                }
                i += 1;
                if fundo == 0 {
                    return Some((de, i));
                }
            }
        }
        b'<' if *b.get(i + 1)? != b'<' => {
            while *b.get(i)? != b'>' {
                i += 1;
            }
            Some((de, i + 1))
        }
        b'<' | b'[' => {
            let (abre, fecha): (usize, &[u8]) = if b[i] == b'[' { (1, b"]") } else { (2, b">>") };
            i += abre;
            loop {
                while branco(*b.get(i)?) {
                    i += 1;
                }
                if b.get(i..i + fecha.len())? == fecha {
                    return Some((de, i + fecha.len()));
                }
                i = peca(b, i)?.1;
            }
        }
        _ => {
            i += 1;
            while !branco(*b.get(i)?) && !b"()<>[]{}/%".contains(&b[i]) {
                i += 1;
            }
            Some((de, i))
        }
    }
}

/// Os pares de um dicionário inteiro: nome, sem a barra, e valor como está escrito.
fn pares(d: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut saida = vec![];
    let mut i = 2;
    while let Some((a, b)) = peca(d, i).filter(|&(a, _)| d[a] == b'/') {
        let Some((c, mut e)) = peca(d, b) else { break };
        // "12 0 R" são três peças e um valor só.
        if d[c].is_ascii_digit() {
            if let Some((f, g)) = peca(d, e).filter(|&(f, _)| d[f].is_ascii_digit()) {
                if let Some((h, j)) = peca(d, g).filter(|&(h, j)| &d[h..j] == b"R") {
                    let _ = (f, h);
                    e = j;
                }
            }
        }
        saida.push((&d[a + 1..b], &d[c..e]));
        i = e;
    }
    saida
}

fn valor<'a>(p: &[(&[u8], &'a [u8])], nome: &str) -> Option<&'a [u8]> {
    p.iter().find(|(n, _)| *n == nome.as_bytes()).map(|p| p.1)
}

fn numero(b: &[u8]) -> Option<u64> {
    std::str::from_utf8(b).ok()?.parse().ok()
}

/// Lê o que o PDFium grava e guarda as fichas, sem os conteúdos (imagens, letras), que são a parte pesada.
pub struct Colheita {
    etapa: Etapa,
    espera: Vec<u8>,
    fichas: HashMap<u32, Vec<u8>>,
}

pub struct Fichas {
    fichas: HashMap<u32, Vec<u8>>,
    /// O índice do original é uma tabela, e não um conteúdo compactado.
    em_tabela: bool,
    /// Primeiro número livre para objetos novos.
    livre: u32,
    /// Raiz, dados do documento, identificação e o lugar do índice anterior.
    resto: Vec<u8>,
}

impl Colheita {
    /// `tamanho`: quantos bytes tem o original, que vem primeiro e é ignorado.
    pub fn nova(tamanho: u64) -> Self {
        Colheita {
            etapa: Etapa::Original(tamanho),
            espera: vec![],
            fichas: HashMap::new(),
        }
    }

    pub fn receber(&mut self, mut b: &[u8]) -> io::Result<()> {
        if let Etapa::Original(falta) = self.etapa {
            let n = falta.min(b.len() as u64);
            b = &b[n as usize..];
            if falta > n {
                self.etapa = Etapa::Original(falta - n);
                return Ok(());
            }
            self.etapa = Etapa::Objetos;
        }
        self.espera.extend_from_slice(b);
        let e = std::mem::take(&mut self.espera);
        let mut usado = 0;
        loop {
            let (antes, resto) = (self.etapa, &e[usado..]);
            let n = self.andar(resto)?;
            usado += n;
            if n == 0 && self.etapa == antes {
                break;
            }
        }
        self.espera = e[usado..].to_vec();
        Ok(())
    }

    /// Trata o que já dá para tratar em `b` e diz quanto consumiu.
    fn andar(&mut self, b: &[u8]) -> io::Result<usize> {
        let marca = FIM_DE_CONTEUDO.len();
        match self.etapa {
            Etapa::Original(_) | Etapa::Indice => Ok(0),
            Etapa::Objetos => self.objeto(b),
            Etapa::Conteudo(falta) => {
                let n = falta.min(b.len());
                self.etapa = if n == falta {
                    Etapa::Fim
                } else {
                    Etapa::Conteudo(falta - n)
                };
                Ok(n)
            }
            Etapa::ConteudoAteMarca => match b.windows(marca).position(|j| j == FIM_DE_CONTEUDO) {
                Some(n) => {
                    self.etapa = Etapa::Fim;
                    Ok(n)
                }
                None => Ok(b.len().saturating_sub(marca)),
            },
            Etapa::Fim if b.len() < marca => Ok(0),
            Etapa::Fim if !b.starts_with(FIM_DE_CONTEUDO) => {
                Err(dado("conteúdo com fim inesperado"))
            }
            Etapa::Fim => {
                self.etapa = Etapa::Objetos;
                Ok(marca)
            }
        }
    }

    fn objeto(&mut self, b: &[u8]) -> io::Result<usize> {
        // `None` quando ainda falta um pedaço.
        let partes = || {
            let (a, x) = peca(b, 0)?;
            if &b[a..x] == b"xref" {
                return Some(None);
            }
            let (_, y) = peca(b, x)?;
            let (_, z) = peca(b, y)?;
            let (d, w) = peca(b, z)?;
            b.get(w + FIM_DE_OBJETO.len())?;
            Some(Some((&b[a..x], d, w)))
        };
        let (n, d, w) = match partes() {
            None => return Ok(0),
            Some(None) => {
                self.etapa = Etapa::Indice;
                return Ok(0);
            }
            Some(Some(p)) => p,
        };
        let n = numero(n).ok_or_else(|| dado("objeto sem número"))? as u32;
        if b[w..].starts_with(FIM_DE_OBJETO) {
            self.fichas.insert(n, b[d..w].to_vec());
            return Ok(w + FIM_DE_OBJETO.len());
        }
        const ABRE: &[u8] = b"stream\r\n";
        if !b[w..].starts_with(ABRE) {
            return Err(dado("objeto com fim inesperado"));
        }
        let p = pares(&b[d..w]);
        if valor(&p, "W").is_some() && valor(&p, "Root").is_some() {
            self.etapa = Etapa::Indice;
            return Ok(0);
        }
        self.etapa = match valor(&p, "Length").and_then(numero) {
            Some(l) => Etapa::Conteudo(l as usize),
            None => Etapa::ConteudoAteMarca,
        };
        Ok(w + ABRE.len())
    }

    /// Falha quando o arquivo não aceita acréscimo: índice danificado ou conteúdo cifrado, que exigiria cifrar o texto novo.
    pub fn terminar(self) -> io::Result<Fichas> {
        if self.etapa != Etapa::Indice {
            return Err(dado("gravação sem índice"));
        }
        let b = self.espera;
        let em_tabela = peca(&b, 0).is_some_and(|(a, x)| &b[a..x] == b"xref");
        let dicionario = if em_tabela {
            let i = b.windows(9).rposition(|j| j == b"trailer\r\n");
            i.and_then(|i| peca(&b, i + 7))
        } else {
            (0..3)
                .try_fold(0, |i, _| peca(&b, i).map(|p| p.1))
                .and_then(|i| peca(&b, i))
        };
        let (a, z) = dicionario.ok_or_else(|| dado("índice cortado"))?;
        let p = pares(&b[a..z]);
        if valor(&p, "Prev").and_then(numero).is_none_or(|v| v == 0) {
            return Err(dado("sem índice anterior"));
        }
        if valor(&p, "Encrypt").is_some() {
            return Err(dado("cifrado"));
        }
        let livre = valor(&p, "Size").and_then(numero).unwrap_or(0) as u32;
        let mut resto = vec![];
        for nome in ["Root", "Info", "ID", "Prev"] {
            if let Some(v) = valor(&p, nome) {
                write!(resto, "/{nome} ")?;
                resto.extend_from_slice(v);
            }
        }
        if livre == 0 || valor(&p, "Root").is_none() {
            return Err(dado("índice incompleto"));
        }
        Ok(Fichas {
            fichas: self.fichas,
            em_tabela,
            livre,
            resto,
        })
    }
}

/// O número do objeto, se o valor for só uma referência a ele.
fn referencia(v: &[u8]) -> Option<u32> {
    let (a, x) = peca(v, 0)?;
    v.ends_with(b"R")
        .then(|| numero(&v[a..x]))
        .flatten()
        .map(|n| n as u32)
}

impl Fichas {
    /// Segue a referência, se for uma. Falha se o objeto não tiver vindo na colheita.
    fn seguir<'a>(&'a self, v: &'a [u8]) -> io::Result<&'a [u8]> {
        match referencia(v) {
            None => Ok(v),
            Some(n) => self
                .fichas
                .get(&n)
                .map(Vec::as_slice)
                .ok_or_else(|| dado("ficha que não veio")),
        }
    }

    /// A ficha da página marcada com `indice`.
    fn pagina(&self, indice: i32) -> io::Result<(u32, &[u8])> {
        let marcada = |d: &[u8]| {
            d.starts_with(b"<<")
                && valor(&pares(d), "ArtBox").is_some_and(|v| {
                    let n: Vec<f32> = String::from_utf8_lossy(&v[1..v.len() - 1])
                        .split_whitespace()
                        .filter_map(|n| n.parse().ok())
                        .collect();
                    n.len() == 4 && n[0] == indice as f32 && n[1] == MARCA
                })
        };
        let mut achadas = self.fichas.iter().filter(|(_, d)| marcada(d));
        match (achadas.next(), achadas.next()) {
            (Some((n, d)), None) => Ok((*n, d)),
            _ => Err(dado("página sem ficha própria")),
        }
    }

    /// Recursos da página: letras, imagens e o mais que ela usa. Podem vir da pasta acima dela.
    fn recursos<'a>(&'a self, pagina: &'a [u8]) -> io::Result<&'a [u8]> {
        let mut d = pagina;
        for _ in 0..64 {
            let p = pares(d);
            if let Some(v) = valor(&p, "Resources") {
                return self.seguir(v);
            }
            match valor(&p, "Parent") {
                Some(v) => d = self.seguir(v)?,
                None => break,
            }
        }
        Ok(b"<<>>")
    }
}

/// O que muda numa página.
pub struct Mudanca {
    pub indice: i32,
    /// Instruções que escrevem o texto invisível com a fonte `/RatoOCR`.
    pub texto: Vec<u8>,
    /// Conta que endireita o conteúdo.
    pub endireita: Option<[f32; 6]>,
    /// Novo giro da página, em graus.
    pub giro: Option<i32>,
    /// A caixa de arte que a página já tinha, antes de receber a marca.
    pub arte: Option<[f32; 4]>,
}

pub struct Acrescimo<W: Write> {
    destino: W,
    /// Posição no arquivo inteiro.
    onde: u64,
    proximo: u32,
    fonte: u32,
    /// Número e lugar de cada objeto escrito.
    objetos: Vec<(u32, u64)>,
}

impl<W: Write> Acrescimo<W> {
    /// `destino` já tem os `tamanho` bytes do original e continua dali.
    pub fn novo(destino: W, tamanho: u64, f: &Fichas) -> Self {
        Acrescimo {
            destino,
            onde: tamanho,
            proximo: f.livre + 1,
            fonte: f.livre,
            objetos: vec![],
        }
    }

    fn numero_novo(&mut self) -> u32 {
        self.proximo += 1;
        self.proximo - 1
    }

    fn por(&mut self, b: &[u8]) -> io::Result<()> {
        self.onde += b.len() as u64;
        self.destino.write_all(b)
    }

    fn objeto(&mut self, n: u32, corpo: &[u8]) -> io::Result<()> {
        // O original pode terminar sem quebra de linha.
        self.por(b"\n")?;
        self.objetos.push((n, self.onde));
        self.por(format!("{n} 0 obj\n").as_bytes())?;
        self.por(corpo)?;
        self.por(b"\nendobj\n")
    }

    fn conteudo(&mut self, extra: &str, dados: &[u8]) -> io::Result<u32> {
        let n = self.numero_novo();
        let z = miniz_oxide::deflate::compress_to_vec_zlib(dados, 6);
        let mut c =
            format!("<</Filter/FlateDecode/Length {}{extra}>>stream\n", z.len()).into_bytes();
        c.extend(z);
        c.extend(b"\nendstream");
        self.objeto(n, &c)?;
        Ok(n)
    }

    pub fn pagina(&mut self, f: &Fichas, m: &Mudanca) -> io::Result<()> {
        let (n, ficha) = f.pagina(m.indice)?;
        let p = pares(ficha);
        // Primeiro tudo o que pode falhar, para não deixar peças soltas.
        let recursos = pares(f.recursos(ficha)?);
        let letras = match valor(&recursos, "Font") {
            Some(v) => pares(f.seguir(v)?),
            None => vec![],
        };
        let mut antigos: &[u8] = valor(&p, "Contents").unwrap_or_default();
        // Uma referência leva ao próprio conteúdo ou a uma lista deles.
        if let Some(lista) = referencia(antigos).and_then(|r| f.fichas.get(&r)) {
            antigos = lista;
        }
        if antigos.starts_with(b"[") {
            antigos = &antigos[1..antigos.len() - 1];
        }

        // O texto vem antes do desenho, onde nada do que a página já faz o desloca. É invisível, então não aparece.
        let texto = self.conteudo("", &m.texto)?;
        let mut d = b"<<".to_vec();
        for (nome, v) in &p {
            let sai = [&b"Contents"[..], b"Resources", b"ArtBox"].contains(nome)
                || (*nome == b"Rotate" && m.giro.is_some());
            if !sai {
                par(&mut d, nome, v);
            }
        }
        if let Some([e, b, r, t]) = m.arte {
            write!(d, "/ArtBox[{e} {b} {r} {t}]")?;
        }
        if let Some(g) = m.giro {
            write!(d, "/Rotate {g}")?;
        }
        write!(d, "/Contents[{texto} 0 R ")?;
        if let Some([a, b, c, dd, e, ff]) = m.endireita {
            let conta = format!("q {a:.7} {b:.7} {c:.7} {dd:.7} {e:.4} {ff:.4} cm\n");
            let (x, y) = (
                self.conteudo("", conta.as_bytes())?,
                self.conteudo("", b"\nQ\n")?,
            );
            write!(d, "{x} 0 R ")?;
            d.extend_from_slice(antigos);
            write!(d, " {y} 0 R]")?;
        } else {
            d.extend_from_slice(antigos);
            write!(d, "]")?;
        }
        write!(d, "/Resources<<")?;
        for (nome, v) in recursos.iter().filter(|(n, _)| *n != b"Font") {
            par(&mut d, nome, v);
        }
        write!(d, "/Font<<")?;
        for (nome, v) in letras.iter().filter(|(n, _)| *n != FONTE.as_bytes()) {
            par(&mut d, nome, v);
        }
        write!(d, "/{FONTE} {} 0 R>>>>>>", self.fonte)?;
        self.objeto(n, &d)
    }

    /// A fonte do Tesseract: um desenho só, em branco, que serve para qualquer letra. Cada uma tem meio corpo de largura.
    fn escrever_fonte(&mut self) -> io::Result<()> {
        let arquivo = self.conteudo(
            &format!("/Length1 {}", crate::camada::INVISIVEL_TTF.len()),
            crate::camada::INVISIVEL_TTF,
        )?;
        let mapa = self.conteudo("", &crate::camada::mapa_da_fonte())?;
        let nomes = self.conteudo("", crate::camada::cmap().as_bytes())?;
        let ficha = self.numero_novo();
        self.objeto(ficha, format!("<</Type/FontDescriptor/FontName/GlyphLessFont/Flags 5/FontBBox[0 0 500 1000]/ItalicAngle 0/Ascent 1000/Descent -1/CapHeight 1000/StemV 80/FontFile2 {arquivo} 0 R>>").as_bytes())?;
        let filha = self.numero_novo();
        self.objeto(filha, format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/GlyphLessFont/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/CIDToGIDMap {mapa} 0 R/DW 500/FontDescriptor {ficha} 0 R>>").as_bytes())?;
        self.objeto(self.fonte, format!("<</Type/Font/Subtype/Type0/BaseFont/GlyphLessFont/Encoding/Identity-H/DescendantFonts[{filha} 0 R]/ToUnicode {nomes} 0 R>>").as_bytes())
    }

    /// Escreve a fonte e o índice novo, ligado ao antigo.
    pub fn terminar(mut self, f: &Fichas) -> io::Result<W> {
        self.escrever_fonte()?;
        self.por(b"\n")?;
        let lugar = self.onde;
        if !f.em_tabela {
            // Este índice também é um objeto e se inclui a si mesmo.
            let n = self.numero_novo();
            self.objetos.push((n, lugar));
        }
        self.objetos.sort_unstable();
        let faixas: Vec<&[(u32, u64)]> = self.objetos.chunk_by(|a, b| a.0 + 1 == b.0).collect();
        let tamanho = self.proximo;
        let mut s: Vec<u8> = vec![];
        if f.em_tabela {
            writeln!(s, "xref")?;
            for x in faixas {
                writeln!(s, "{} {}", x[0].0, x.len())?;
                for (_, o) in x {
                    write!(s, "{o:010} 00000 n\r\n")?;
                }
            }
            write!(s, "trailer\n<</Size {tamanho}")?;
            s.extend_from_slice(&f.resto);
            write!(s, ">>")?;
        } else {
            let mut d = String::new();
            for x in faixas {
                d += &format!("{} {} ", x[0].0, x.len());
            }
            write!(
                s,
                "{} 0 obj\n<</Type/XRef/Size {tamanho}/W[1 5 1]/Index[{}]/Length {}",
                tamanho - 1,
                d.trim_end(),
                self.objetos.len() * 7
            )?;
            s.extend_from_slice(&f.resto);
            writeln!(s, ">>stream")?;
            for (_, o) in &self.objetos {
                s.push(1);
                s.extend(&o.to_be_bytes()[3..]);
                s.push(0);
            }
            write!(s, "\nendstream\nendobj")?;
        }
        write!(s, "\nstartxref\n{lugar}\n%%EOF\n")?;
        self.por(&s)?;
        self.destino.flush()?;
        Ok(self.destino)
    }
}

fn par(d: &mut Vec<u8>, nome: &[u8], v: &[u8]) {
    d.push(b'/');
    d.extend_from_slice(nome);
    d.push(b' ');
    d.extend_from_slice(v);
}

#[cfg(test)]
mod testes {
    use super::*;

    const GRAVADO: &[u8] = b"ORIGINAL1 0 obj\r\n<</Kids[ 4 0 R ]/Resources 6 0 R >>\r\nendobj\r\n\
        4 0 obj\r\n<</ArtBox[ 0 -7777 1 -7776]/Contents 21 0 R /Parent 1 0 R /T(a \\) (b) >> )/K[ 1 <</A/B>> ]>>\r\nendobj\r\n\
        5 0 obj\r\n<</ArtBox[ 1 -7777 2 -7776]/Contents 9 0 R /Resources<</Font 7 0 R /XObject<</I 7 0 R >>>>/Rotate 90>>\r\nendobj\r\n\
        6 0 obj\r\n<</Font<</F1 30 0 R >>/ProcSet[/PDF]>>\r\nendobj\r\n\
        7 0 obj\r\n<</Subtype/Image/Length 5>>stream\r\nABCDE\r\nendstream\r\nendobj\r\n\
        8 0 obj\r\n<</Length 0>>stream\r\n\r\nendstream\r\nendobj\r\n\
        9 0 obj\r\n<</Length 11 0 R /X/Y>>stream\r\nQ q\r\nendstrea\r\nendstream\r\nendobj\r\n\
        21 0 obj\r\n[ 8 0 R  9 0 R ]\r\nendobj\r\n";
    const TABELA: &[u8] = b"xref\r\n0 2\r\nlixo\r\ntrailer\r\n<</Info 2 0 R /Root 1 0 R /Size 31/Prev 5/ID[<AA><BB>]>>\r\nstartxref\r\n99\r\n%%EOF\r\n";
    const NOVO: &[u8] = b"31 0 obj <</Root 1 0 R /Size 32/Prev 5/W[0 4 1]/Index[4 1]/Length 5>>stream\r\n12345\r\nendstream\r\nstartxref\r\n9\r\n%%EOF\r\n";

    fn colher(fim: &[u8], bloco: usize) -> Fichas {
        let mut c = Colheita::nova(8);
        for b in [GRAVADO, fim].concat().chunks(bloco) {
            c.receber(b).unwrap();
        }
        c.terminar().unwrap()
    }

    fn mudanca(indice: i32) -> Mudanca {
        Mudanca {
            indice,
            texto: b"BT ET".to_vec(),
            endireita: None,
            giro: None,
            arte: None,
        }
    }

    #[test]
    fn colhe_as_fichas_em_blocos_de_qualquer_tamanho() {
        let inteira = colher(TABELA, 10_000);
        for bloco in [1, 7, 64] {
            assert_eq!(colher(TABELA, bloco).fichas, inteira.fichas);
        }
        let mut n: Vec<_> = inteira.fichas.keys().copied().collect();
        n.sort_unstable();
        assert_eq!(n, [1, 4, 5, 6, 21], "sem os conteúdos");
        assert_eq!(inteira.pagina(1).unwrap().0, 5);
        assert!(inteira.pagina(2).is_err());
        assert_eq!((inteira.livre, inteira.em_tabela), (31, true));
        assert!(!colher(NOVO, 13).em_tabela);
    }

    #[test]
    fn acrescenta_sem_perder_nada_da_pagina() {
        for fim in [TABELA, NOVO] {
            let f = colher(fim, 64);
            let mut a = Acrescimo::novo(b"ORIGINAL".to_vec(), 8, &f);
            a.pagina(&f, &mudanca(0)).unwrap();
            // A segunda página tem as letras numa ficha que não veio: recusa, sem deixar peças soltas.
            let antes = a.destino.len();
            assert!(a.pagina(&f, &mudanca(1)).is_err());
            assert_eq!(a.destino.len(), antes);
            let s = a.terminar(&f).unwrap();
            let t = String::from_utf8_lossy(&s);
            let n = f.livre;
            assert!(
                t.contains(&format!(
                    "4 0 obj\n<</Parent 1 0 R/T (a \\) (b) >> )/K [ 1 <</A/B>> ]/Contents[{} 0 R  8 0 R  9 0 R ]/Resources<</ProcSet [/PDF]/Font<</F1 30 0 R/RatoOCR {n} 0 R>>>>>>\nendobj",
                    n + 1
                )),
                "{t}"
            );
            assert!(t.contains("/Root 1 0 R") && t.contains("/Prev 5"));
            let fim = s.windows(10).rposition(|j| j == b"startxref\n").unwrap();
            let onde: usize = t[t.rfind("startxref\n").unwrap() + 10..]
                .lines()
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let indice = &s[onde..fim];
            if f.em_tabela {
                // Cada entrada da tabela leva ao objeto certo, e tem exatos 20 bytes.
                let linhas = String::from_utf8_lossy(indice).into_owned();
                assert!(linhas.starts_with("xref\n4 1\n"));
                let lugar: usize = linhas["xref\n4 1\n".len()..][..10].parse().unwrap();
                assert!(s[lugar..].starts_with(b"4 0 obj\n"));
                assert_eq!(&linhas["xref\n4 1\n".len()..][10..20], " 00000 n\r\n");
            } else {
                assert!(indice.starts_with(format!("{} 0 obj\n<</Type/XRef", n + 7).as_bytes()));
            }
        }
    }

    #[test]
    fn endireita_gira_e_devolve_a_caixa() {
        let f = colher(TABELA, 64);
        let mut a = Acrescimo::novo(vec![], 0, &f);
        let m = Mudanca {
            endireita: Some([1.0, 0.0, 0.0, 1.0, 5.0, 6.0]),
            giro: Some(180),
            arte: Some([0.0, 0.0, 10.5, 20.0]),
            ..mudanca(0)
        };
        a.pagina(&f, &m).unwrap();
        let s = String::from_utf8_lossy(&a.destino).into_owned();
        assert!(s.contains("/ArtBox[0 0 10.5 20]/Rotate 180/Contents[32 0 R 33 0 R  8 0 R  9 0 R  34 0 R]/Resources"), "{s}");
    }

    #[test]
    fn recusa_o_que_nao_da_para_acrescentar() {
        for trailer in [
            "<</Size 2/Root 1 0 R>>",
            "<</Size 2/Root 1 0 R/Prev 0>>",
            "<</Size 2/Root 1 0 R/Prev 9/Encrypt 3 0 R>>",
        ] {
            let mut c = Colheita::nova(0);
            c.receber(format!("1 0 obj\r\n<<>>\r\nendobj\r\nxref\r\n0 1\r\ntrailer\r\n{trailer}\r\nstartxref\r\n").as_bytes()).unwrap();
            assert!(c.terminar().is_err(), "{trailer}");
        }
    }
}
