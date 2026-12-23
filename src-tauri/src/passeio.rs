//! Percorre as páginas de um PDF e descobre onde cada imagem aparece e com que tamanho, o que dá a resolução real dela.

use crate::pdf::{nome, Pdf};
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Object, ObjectId};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Conta = [f64; 6];
const PARADA: Conta = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Primeiro `a`, depois `b`.
fn seguida(a: &Conta, b: &Conta) -> Conta {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn conta(v: &[f64]) -> Option<Conta> {
    v.try_into().ok()
}

/// O que a imagem é dentro do PDF.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Papel {
    /// O que se vê.
    Desenho,
    /// Transparência de outra imagem.
    Alfa,
    /// Só um recorte, pintado com a cor do momento, ou que recorta outra imagem.
    Recorte,
    /// Uma página inteira a retratar, e não uma imagem que já existe. O número é o da página, a partir de zero.
    Folha(i32),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: ObjectId,
    pub papel: Papel,
    pub w: usize,
    pub h: usize,
    /// Largura e altura no papel, em polegadas. A maior, se a imagem se repete.
    pub lado: [f64; 2],
    /// Só preto e branco.
    pub um_bit: bool,
    pub cinza: bool,
    /// Tem um recorte próprio, que é quem dá a nitidez.
    pub recortada: bool,
    /// Faz parte de uma página escaneada, e não é só uma figura no meio de texto nativo.
    pub escaneada: bool,
}

impl Item {
    /// Uma página a retratar, com a largura e a altura dela em pontos.
    pub fn folha(n: i32, id: ObjectId, w: f64, h: f64) -> Self {
        Item {
            id,
            papel: Papel::Folha(n),
            w: 0,
            h: 0,
            lado: [w / 72.0, h / 72.0],
            um_bit: false,
            cinza: false,
            recortada: false,
            escaneada: true,
        }
    }

    pub fn dpi(&self) -> [f64; 2] {
        [self.w as f64 / self.lado[0], self.h as f64 / self.lado[1]]
    }
}

#[derive(Default)]
pub struct Achados {
    pub itens: Vec<Item>,
    /// Imagens que ficam como estão, por usarem um recurso que não se pode recomprimir sem risco.
    pub intocadas: usize,
    /// Resolução da imagem que cobre cada página. `None` nas de texto nativo.
    pub folhas: Vec<Option<f64>>,
}

struct Passeio<'a> {
    pdf: &'a Pdf,
    /// Imagens de cada grupo, já com as dos grupos de dentro. O timbre repetido em mil páginas só se percorre uma vez.
    grupos: HashMap<ObjectId, Rc<Vec<(ObjectId, Conta)>>>,
    embutidas: usize,
}

impl Passeio<'_> {
    fn conteudo(
        &mut self,
        bytes: &[u8],
        recursos: &Dictionary,
        fundo: u8,
    ) -> Vec<(ObjectId, Conta)> {
        let pdf = self.pdf;
        let nomes = pdf.em(recursos, b"XObject");
        if nomes.is_none_or(|n| n.is_empty()) && !bytes.windows(3).any(|j| j == b"BI ") {
            return vec![]; // só texto e traços
        }
        let (mut saida, mut pilha, mut m) = (vec![], vec![], PARADA);
        for op in Content::<Vec<Operation>>::decode_iter(bytes) {
            let Ok(op) = op else { break };
            match op.operator.as_str() {
                "q" => pilha.push(m),
                "Q" => m = pilha.pop().unwrap_or(m),
                "cm" => {
                    let v: Vec<f64> = op
                        .operands
                        .iter()
                        .filter_map(|o| o.as_float_f64().ok())
                        .collect();
                    if let Some(c) = conta(&v) {
                        m = seguida(&c, &m);
                    }
                }
                "BI" => self.embutidas += 1,
                "Do" => {
                    let chave = op.operands.first().and_then(|o| o.as_name().ok());
                    let id = chave
                        .and_then(|c| nomes?.get(c).ok())
                        .and_then(|o| o.as_reference().ok());
                    let Some((id, s)) = id.and_then(|id| Some((id, pdf.peca(id)?))) else {
                        continue;
                    };
                    match nome(&s.dict, b"Subtype") {
                        b"Image" => saida.push((id, m)),
                        b"Form" if fundo < 12 => {
                            let dentro = self.grupo(id, recursos, fundo);
                            saida.extend(dentro.iter().map(|(i, c)| (*i, seguida(c, &m))));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        saida
    }

    fn grupo(
        &mut self,
        id: ObjectId,
        de_fora: &Dictionary,
        fundo: u8,
    ) -> Rc<Vec<(ObjectId, Conta)>> {
        if let Some(g) = self.grupos.get(&id) {
            return g.clone();
        }
        // Um grupo que contém a si mesmo, por defeito do arquivo, não prende o passeio.
        self.grupos.insert(id, Rc::default());
        let pdf = self.pdf;
        let Some(s) = pdf.peca(id) else {
            return Rc::default();
        };
        let recursos = pdf.em(&s.dict, b"Resources").unwrap_or(de_fora);
        let m = s
            .dict
            .get(b"Matrix")
            .map(|o| pdf.numeros(o))
            .unwrap_or_default();
        let m = conta(&m).unwrap_or(PARADA);
        let mut v = self.conteudo(&pdf.aberto(s), recursos, fundo + 1);
        v.iter_mut().for_each(|(_, c)| *c = seguida(c, &m));
        let v = Rc::new(v);
        self.grupos.insert(id, v.clone());
        v
    }

    /// Imagens dentro de carimbos e outras anotações. O tamanho sai da moldura, que é o que se vê.
    fn notas(&mut self, pagina: &Dictionary) -> Vec<(ObjectId, Conta)> {
        let pdf = self.pdf;
        let mut saida = vec![];
        let lista = pagina
            .get(b"Annots")
            .ok()
            .and_then(|o| pdf.doc.dereference(o).ok());
        let Some((_, Object::Array(lista))) = lista else {
            return saida;
        };
        let vazio = Dictionary::new();
        for nota in lista.iter().filter_map(|o| pdf.ficha(o)) {
            let moldura = nota
                .get(b"Rect")
                .map(|o| pdf.numeros(o))
                .unwrap_or_default();
            let Some(normal) = pdf.em(nota, b"AP").and_then(|a| a.get(b"N").ok()) else {
                continue;
            };
            // Um desenho só, ou um para cada estado.
            let mut desenhos = vec![normal];
            if let Ok((_, Object::Dictionary(d))) = pdf.doc.dereference(normal) {
                desenhos = d.iter().map(|(_, o)| o).collect();
            }
            for id in desenhos.iter().filter_map(|o| o.as_reference().ok()) {
                let Some(s) = pdf.peca(id) else { continue };
                let caixa = s
                    .dict
                    .get(b"BBox")
                    .map(|o| pdf.numeros(o))
                    .unwrap_or_default();
                let mut m = PARADA;
                if let ([a, b, c, d], [e, f, g, h]) = (&moldura[..], &caixa[..]) {
                    if g != e && h != f {
                        m[0] = ((c - a) / (g - e)).abs();
                        m[3] = ((d - b) / (h - f)).abs();
                    }
                }
                let dentro = self.grupo(id, &vazio, 1);
                saida.extend(dentro.iter().map(|(i, c)| (*i, seguida(c, &m))));
            }
        }
        saida
    }
}

/// Quantos valores tem cada ponto nessa forma de cor, quando é uma das simples.
pub fn canais(pdf: &Pdf, d: &Dictionary) -> Option<usize> {
    let cor = pdf.doc.dereference(d.get(b"ColorSpace").ok()?).ok()?.1;
    match cor {
        Object::Name(n) => match n.as_slice() {
            b"DeviceGray" | b"CalGray" => Some(1),
            b"DeviceRGB" | b"CalRGB" => Some(3),
            _ => None,
        },
        Object::Array(v) => match v.first()?.as_name().ok()? {
            b"CalGray" => Some(1),
            b"CalRGB" => Some(3),
            b"ICCBased" => {
                let n = pdf.ficha(v.get(1)?)?.get(b"N").ok()?.as_i64().ok()?;
                usize::try_from(n).ok()
            }
            _ => None,
        },
        _ => None,
    }
}

pub fn filtros(pdf: &Pdf, d: &Dictionary) -> Vec<Vec<u8>> {
    let Ok((_, f)) = d.get(b"Filter").and_then(|f| pdf.doc.dereference(f)) else {
        return vec![];
    };
    match f {
        Object::Name(n) => vec![n.clone()],
        Object::Array(v) => v
            .iter()
            .filter_map(|o| Some(pdf.doc.dereference(o).ok()?.1.as_name().ok()?.to_vec()))
            .collect(),
        _ => vec![],
    }
}

fn medida(pdf: &Pdf, d: &Dictionary, chave: &[u8]) -> usize {
    let n = d.get(chave).and_then(|o| pdf.doc.dereference(o));
    n.ok()
        .and_then(|(_, o)| o.as_i64().ok())
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
}

/// A ficha da imagem, se der para mexer nela sem risco.
fn item(pdf: &Pdf, id: ObjectId, papel: Papel, lado: [f64; 2]) -> Option<Item> {
    let d = &pdf.peca(id)?.dict;
    let (w, h) = (medida(pdf, d, b"Width"), medida(pdf, d, b"Height"));
    let recorte = matches!(d.get(b"ImageMask"), Ok(Object::Boolean(true)));
    let recortada = d.has(b"Mask") || d.has(b"SMask");
    // Uma cor que vale como transparente, a transparência dentro da própria imagem ou o fundo já misturado nela.
    let mascara = d.get(b"Mask").and_then(|m| pdf.doc.dereference(m));
    let delicada = matches!(mascara, Ok((_, Object::Array(_))))
        || medida(pdf, d, b"SMaskInData") != 0
        || d.has(b"Matte")
        || pdf.em(d, b"SMask").is_some_and(|m| m.has(b"Matte"));
    if delicada
        || w < 2
        || h < 2
        || w.max(h) > 60_000
        || w * h < 600
        || lado.iter().any(|l| *l <= 0.0)
    {
        return None;
    }
    let filtros = filtros(pdf, d);
    let ultimo = filtros.last().map(Vec::as_slice).unwrap_or_default();
    let cor = canais(pdf, d);
    let fax = matches!(ultimo, b"CCITTFaxDecode" | b"JBIG2Decode");
    let um_bit =
        recorte || (medida(pdf, d, b"BitsPerComponent") == 1 || fax) && matches!(cor, Some(1));
    Some(Item {
        id,
        papel: if recorte { Papel::Recorte } else { papel },
        w,
        h,
        lado,
        um_bit,
        cinza: um_bit || cor == Some(1) || papel == Papel::Alfa,
        recortada,
        escaneada: false,
    })
}

pub fn achar(pdf: &Pdf, paginas: &[ObjectId]) -> Achados {
    let mut p = Passeio {
        pdf,
        grupos: HashMap::new(),
        embutidas: 0,
    };
    let mut a = Achados::default();
    let (mut ordem, mut lados) = (vec![], HashMap::<ObjectId, [f64; 2]>::new());
    let mut das_folhas = HashSet::new();
    let vazio = Dictionary::new();
    for id in paginas {
        let mut principal: Option<f64> = None;
        if let Ok(d) = pdf.doc.get_dictionary(*id) {
            let unidade = d
                .get(b"UserUnit")
                .and_then(Object::as_float_f64)
                .unwrap_or(1.0);
            let caixa = pdf
                .herdado(d, b"MediaBox")
                .map(|o| pdf.numeros(o))
                .unwrap_or_default();
            let area = match caixa[..] {
                [a, b, c, d] => ((c - a) * (d - b)).abs(),
                _ => 612.0 * 792.0,
            };
            let recursos = pdf
                .herdado(d, b"Resources")
                .and_then(|o| pdf.ficha(o))
                .unwrap_or(&vazio);
            let mut vistas = p.conteudo(&bytes_da_pagina(pdf, d), recursos, 0);
            let do_papel = vistas.len();
            vistas.extend(p.notas(d));
            // Tiras de um scanner cobrem pouco, uma por uma, e a folha inteira, juntas.
            let cobre = |m: &Conta| (m[0] * m[3] - m[1] * m[2]).abs() / area;
            let escaneada = vistas[..do_papel]
                .iter()
                .map(|(_, m)| cobre(m))
                .sum::<f64>()
                >= 0.5;
            for (i, (id, m)) in vistas.iter().enumerate() {
                let lado = [m[0].hypot(m[1]), m[2].hypot(m[3])].map(|v| v * unidade / 72.0);
                let l = lados.entry(*id).or_insert_with(|| {
                    ordem.push(*id);
                    [0.0; 2]
                });
                *l = [l[0].max(lado[0]), l[1].max(lado[1])];
                if escaneada && i < do_papel && lado[0] > 0.0 && cobre(m) >= 0.02 {
                    das_folhas.insert(*id);
                    let largura = pdf.peca(*id).map_or(0, |s| medida(pdf, &s.dict, b"Width"));
                    let dpi = largura as f64 / lado[0];
                    principal = Some(principal.unwrap_or(0.0).max(dpi));
                }
            }
        }
        a.folhas.push(principal);
    }
    let mut vistos = HashSet::new();
    for id in ordem {
        if !vistos.insert(id) {
            continue;
        }
        let escaneada = das_folhas.contains(&id);
        let como = |i: Item| Item { escaneada, ..i };
        let Some(i) = item(pdf, id, Papel::Desenho, lados[&id]).map(como) else {
            // Ícones e fios não contam: ninguém nota.
            let grande = pdf.peca(id).is_some_and(|s| {
                medida(pdf, &s.dict, b"Width") * medida(pdf, &s.dict, b"Height") > 40_000
            });
            a.intocadas += usize::from(grande);
            continue;
        };
        a.itens.push(i);
        let d = &pdf.peca(id).expect("acabou de ser lida").dict;
        for (chave, papel) in [(&b"SMask"[..], Papel::Alfa), (b"Mask", Papel::Recorte)] {
            let mascara = d.get(chave).ok().and_then(|o| o.as_reference().ok());
            if let Some(m) = mascara.filter(|m| vistos.insert(*m)) {
                a.itens.extend(item(pdf, m, papel, lados[&id]).map(como));
            }
        }
    }
    a.intocadas += p.embutidas;
    a
}

fn bytes_da_pagina(pdf: &Pdf, d: &Dictionary) -> Vec<u8> {
    let Ok((id, o)) = d.get(b"Contents").and_then(|o| pdf.doc.dereference(o)) else {
        return vec![];
    };
    match o {
        Object::Array(v) => {
            let partes = v.iter().filter_map(|o| pdf.peca(o.as_reference().ok()?));
            partes
                .flat_map(|s| [pdf.aberto(s), b"\n".to_vec()])
                .flatten()
                .collect()
        }
        _ => id
            .and_then(|id| pdf.peca(id))
            .map_or(vec![], |s| pdf.aberto(s)),
    }
}
