//! O PDF visto por dentro, peça por peça, e a gravação de um arquivo novo só com as peças que a leitura alcança.
//! As imagens não vão para a memória: ficam no disco e são lidas quando chega a vez de cada uma.

use crate::copia::Provisorio;
use crate::erro::{erro, Erro, Resultado};
use lopdf::{Dictionary, Document, EncryptionState, LoadOptions, Object, ObjectId, Stream, Writer};
use memmap2::Mmap;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::Path;

/// Um conteúdo comprimido pode inflar sem limite. Nenhuma página de verdade chega perto disto.
const INFLADO: usize = 256 << 20;
/// Anotações nossas na ficha de uma imagem que ficou no disco: onde começa e quantos bytes tem. Nunca são gravadas.
const COMECO: &[u8] = b"RatoComeco";
const TAMANHO: &[u8] = b"RatoTamanho";

pub struct Pdf {
    pub doc: Document,
    bytes: Bytes,
    /// Há arquivos com lixo antes do cabeçalho, e as posições contam a partir dele.
    inicio: usize,
}

/// Arquivo pequeno vai inteiro para a memória. O grande é copiado para Temporários e lido dali aos poucos: se o pendrive
/// com o original for tirado no meio, o app não cai.
enum Bytes {
    Memoria(Vec<u8>),
    Disco(Mmap, #[allow(dead_code)] Provisorio),
}
const PEQUENO: u64 = 150_000_000;

impl std::ops::Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Memoria(v) => v,
            Bytes::Disco(m, _) => m,
        }
    }
}

impl Bytes {
    fn ler(caminho: &Path, temporarios: &Path) -> Resultado<Self> {
        if fs::metadata(caminho)?.len() <= PEQUENO {
            return Ok(Bytes::Memoria(fs::read(caminho)?));
        }
        let copia = Provisorio::em(temporarios, "copia");
        fs::copy(caminho, &copia.0)?;
        // SEGURANÇA: a cópia é só nossa, ninguém a muda, e ela só é apagada depois de o mapa se fechar.
        let mapa = unsafe { Mmap::map(&File::open(&copia.0)?)? };
        Ok(Bytes::Disco(mapa, copia))
    }
}

impl From<lopdf::Error> for Erro {
    fn from(e: lopdf::Error) -> Self {
        Erro {
            codigo: "formato",
            texto: format!("O arquivo tem um formato inesperado: {e}"),
        }
    }
}

pub fn nome<'a>(d: &'a Dictionary, chave: &[u8]) -> &'a [u8] {
    d.get(chave).and_then(Object::as_name).unwrap_or_default()
}

/// Deixa no disco o conteúdo das imagens, que é a parte pesada.
fn sem_imagens(id: ObjectId, o: &mut Object) -> Option<(ObjectId, Object)> {
    if let Object::Stream(s) = o {
        if nome(&s.dict, b"Subtype") == b"Image" {
            if let Some(onde) = s.start_position.take() {
                s.dict.set(COMECO, onde as i64);
                // Sem conteúdo: o tamanho está em outro objeto, e se descobre depois.
                if !s.content.is_empty() {
                    s.dict.set(TAMANHO, s.content.len() as i64);
                    s.content = vec![];
                }
            }
        }
    }
    Some((id, o.clone()))
}

impl Pdf {
    pub fn abrir(caminho: &Path, senha: Option<&str>, temporarios: &Path) -> Resultado<Self> {
        let bytes = Bytes::ler(caminho, temporarios)?;
        let inicio = bytes
            .windows(5)
            .position(|j| j == b"%PDF-")
            .unwrap_or_default();
        let ler = |leve: bool, refazer: bool| {
            Document::load_mem_with_options(
                &bytes,
                LoadOptions {
                    password: senha.map(str::to_owned),
                    filter: leve.then_some(sem_imagens),
                    force_reconstruct: refazer,
                    ..Default::default()
                },
            )
        };
        let serve = |d: &Document| d.page_iter().next().is_some();
        let mut doc = ler(true, false);
        // Num arquivo cifrado as posições são outras, e as imagens têm de vir já decifradas.
        if !matches!(&doc, Ok(d) if d.encryption_state.is_none() && !d.is_encrypted() && serve(d)) {
            doc = ler(false, false);
        }
        if !matches!(&doc, Ok(d) if serve(d)) {
            doc = ler(false, true);
        }
        let doc = doc?;
        if doc.is_encrypted() {
            return erro("senha", "Este PDF tem senha.");
        }
        if !serve(&doc) {
            return erro("formato", "O arquivo não tem uma lista de páginas.");
        }
        Ok(Pdf { doc, bytes, inicio })
    }

    /// O conteúdo de uma peça, como está no arquivo, ainda comprimido.
    pub fn bruto<'a>(&'a self, s: &'a Stream) -> &'a [u8] {
        let numero = |chave| {
            let n = s.dict.get(chave).ok()?;
            let n = self.doc.dereference(n).ok()?.1.as_i64().ok()?;
            usize::try_from(n).ok()
        };
        let Some(de) = numero(COMECO) else {
            return &s.content;
        };
        let de = self.inicio + de;
        let ate = numero(TAMANHO)
            .or_else(|| numero(b"Length"))
            .map(|n| de + n);
        ate.and_then(|ate| self.bytes.get(de..ate))
            .unwrap_or_default()
    }

    /// O conteúdo de uma peça que não é imagem, já descomprimido. Vazio se não der.
    pub fn aberto(&self, s: &Stream) -> Vec<u8> {
        s.get_plain_content_with_limit(INFLADO).unwrap_or_default()
    }

    pub fn peca(&self, id: ObjectId) -> Option<&Stream> {
        self.doc.get_object(id).ok()?.as_stream().ok()
    }

    /// Segue a referência, se for uma, até um dicionário. Serve também para a ficha de uma peça com conteúdo.
    pub fn ficha<'a>(&'a self, o: &'a Object) -> Option<&'a Dictionary> {
        match self.doc.dereference(o).ok()?.1 {
            Object::Dictionary(d) => Some(d),
            Object::Stream(s) => Some(&s.dict),
            _ => None,
        }
    }

    pub fn em<'a>(&'a self, d: &'a Dictionary, chave: &[u8]) -> Option<&'a Dictionary> {
        self.ficha(d.get(chave).ok()?)
    }

    pub fn numeros(&self, o: &Object) -> Vec<f64> {
        let Ok((_, Object::Array(v))) = self.doc.dereference(o) else {
            return vec![];
        };
        v.iter()
            .filter_map(|n| self.doc.dereference(n).ok()?.1.as_float_f64().ok())
            .collect()
    }

    /// Valor que a página pode herdar da pasta acima dela.
    pub fn herdado<'a>(&'a self, mut d: &'a Dictionary, chave: &[u8]) -> Option<&'a Object> {
        for _ in 0..64 {
            if let Ok(v) = d.get(chave) {
                return Some(v);
            }
            d = self.em(d, b"Parent")?;
        }
        None
    }
}

/// Quais peças entram no arquivo novo e com que número. O que ninguém usa fica de fora, e as repetidas viram uma só.
pub struct Escolha {
    pub ordem: Vec<ObjectId>,
    novo: HashMap<ObjectId, u32>,
}

fn referencias(o: &Object, ve: &mut impl FnMut(ObjectId)) {
    match o {
        Object::Reference(id) => ve(*id),
        Object::Array(v) => v.iter().for_each(|o| referencias(o, ve)),
        Object::Dictionary(d) => d.iter().for_each(|(_, o)| referencias(o, ve)),
        Object::Stream(s) => s.dict.iter().for_each(|(_, o)| referencias(o, ve)),
        _ => {}
    }
}

impl Escolha {
    /// `raiz`: por onde a leitura começa. `primeiro`: o primeiro número livre.
    pub fn nova(pdf: &Pdf, raiz: &Object, primeiro: u32) -> Self {
        let (mut ordem, mut vistos, mut fila) = (vec![], HashSet::new(), vec![]);
        referencias(raiz, &mut |id| fila.push(id));
        while let Some(id) = fila.pop() {
            let Some(o) = pdf.doc.objects.get(&id).filter(|_| vistos.insert(id)) else {
                continue;
            };
            ordem.push(id);
            let antes = fila.len();
            referencias(o, &mut |id| fila.push(id));
            fila[antes..].reverse();
        }
        let mut e = Escolha {
            novo: HashMap::new(),
            ordem,
        };
        let iguais = e.repetidas(pdf);
        e.ordem.retain(|id| !iguais.contains_key(id));
        for (n, id) in e.ordem.iter().enumerate() {
            e.novo.insert(*id, primeiro + n as u32);
        }
        for (id, igual) in iguais {
            e.novo.insert(id, e.novo[&igual]);
        }
        e
    }

    /// Conteúdos idênticos, como a mesma fonte ou o mesmo brasão gravados de novo em cada página de um processo.
    fn repetidas(&self, pdf: &Pdf) -> HashMap<ObjectId, ObjectId> {
        let mut iguais: HashMap<ObjectId, ObjectId> = HashMap::new();
        // Duas voltas: na segunda, a imagem cuja máscara era repetida já aponta para a mesma máscara.
        for _ in 0..2 {
            let ficha = |s: &Stream| {
                let mut d = s.dict.clone();
                for (_, o) in d.iter_mut() {
                    trocar(o, &|id| Some(*iguais.get(&id).unwrap_or(&id)));
                }
                for chave in [COMECO, TAMANHO, b"Length"] {
                    d.remove(chave);
                }
                let mut texto = vec![];
                let _ = Writer::write_object(&mut texto, &Object::Dictionary(d));
                texto
            };
            let mut vistas: HashMap<u64, ObjectId> = HashMap::new();
            let mut achadas = vec![];
            for &id in self.ordem.iter().filter(|id| !iguais.contains_key(id)) {
                let Some(s) = pdf.peca(id) else { continue };
                let (dados, minha) = (pdf.bruto(s), ficha(s));
                let mut conta = DefaultHasher::new();
                (dados, &minha).hash(&mut conta);
                let outra = *vistas.entry(conta.finish()).or_insert(id);
                let igual = outra != id
                    && pdf
                        .peca(outra)
                        .is_some_and(|o| pdf.bruto(o) == dados && ficha(o) == minha);
                if igual {
                    achadas.push((id, outra));
                }
            }
            if achadas.is_empty() {
                break;
            }
            iguais.extend(achadas);
        }
        iguais
    }

    pub fn numero(&self, id: ObjectId) -> Option<u32> {
        self.novo.get(&id).copied()
    }

    /// O objeto com os números novos. Referência a peça que não existe vira nulo, que é o que ela já valia.
    pub fn traduzir(&self, o: &Object) -> Object {
        let mut o = match o {
            Object::Stream(s) => Object::Dictionary(s.dict.clone()),
            o => o.clone(),
        };
        if let Object::Dictionary(d) = &mut o {
            for chave in [COMECO, TAMANHO] {
                d.remove(chave);
            }
        }
        trocar(&mut o, &|id| self.numero(id).map(|n| (n, 0)));
        o
    }

    pub fn traduzir_ficha(&self, d: &Dictionary) -> Dictionary {
        match self.traduzir(&Object::Dictionary(d.clone())) {
            Object::Dictionary(d) => d,
            _ => unreachable!("dicionário continua dicionário"),
        }
    }
}

fn trocar(o: &mut Object, por: &impl Fn(ObjectId) -> Option<ObjectId>) {
    match o {
        Object::Reference(id) => match por(*id) {
            Some(novo) => *id = novo,
            None => *o = Object::Null,
        },
        Object::Array(v) => v.iter_mut().for_each(|o| trocar(o, por)),
        Object::Dictionary(d) => d.iter_mut().for_each(|(_, o)| trocar(o, por)),
        Object::Stream(s) => s.dict.iter_mut().for_each(|(_, o)| trocar(o, por)),
        _ => {}
    }
}

enum Lugar {
    /// Posição no arquivo.
    Solto(u64),
    /// Dentro de outro objeto, junto com outros pequenos.
    Junto(u32, u16),
}

/// Escreve um PDF novo, uma peça por vez, sem guardar nada além do índice.
pub struct Gravador<'a, W: Write> {
    destino: W,
    onde: u64,
    lugares: Vec<(u32, Lugar)>,
    proximo: u32,
    /// Proteção do original, que a cópia mantém.
    cifra: Option<&'a EncryptionState>,
    juntos: Vec<(u32, Vec<u8>)>,
}

fn interno(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

impl<'a, W: Write> Gravador<'a, W> {
    /// `livre`: primeiro número que as peças escolhidas não usam.
    pub fn novo(destino: W, livre: u32, cifra: Option<&'a EncryptionState>) -> io::Result<Self> {
        let mut g = Gravador {
            destino,
            onde: 0,
            lugares: vec![],
            proximo: livre,
            cifra,
            juntos: vec![],
        };
        // Os bytes altos avisam os programas de transporte de que o arquivo não é texto.
        g.por(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n")?;
        Ok(g)
    }

    pub fn tamanho(&self) -> u64 {
        self.onde
    }

    pub fn numero_novo(&mut self) -> u32 {
        self.proximo += 1;
        self.proximo - 1
    }

    fn por(&mut self, b: &[u8]) -> io::Result<()> {
        self.onde += b.len() as u64;
        self.destino.write_all(b)
    }

    fn solto(&mut self, n: u32, corpo: &[u8]) -> io::Result<()> {
        self.lugares.push((n, Lugar::Solto(self.onde)));
        self.por(format!("{n} 0 obj\n").as_bytes())?;
        self.por(corpo)?;
        self.por(b"\nendobj\n")
    }

    /// Um objeto sem conteúdo próprio. Os pequenos são guardados juntos e comprimidos.
    pub fn objeto(&mut self, n: u32, mut o: Object) -> io::Result<()> {
        if let Some(c) = self.cifra {
            lopdf::encryption::encrypt_object(c, (n, 0), &mut o).map_err(interno)?;
        }
        let mut b = vec![];
        Writer::write_object(&mut b, &o)?;
        if self.cifra.is_some() {
            return self.solto(n, &b);
        }
        self.juntos.push((n, b));
        if self.juntos.len() == 200 {
            self.assentar()?;
        }
        Ok(())
    }

    /// Escreve já os objetos pequenos que esperavam companhia.
    pub fn assentar(&mut self) -> io::Result<()> {
        let juntos = std::mem::take(&mut self.juntos);
        if juntos.is_empty() {
            return Ok(());
        }
        let caixa = self.numero_novo();
        let (mut indice, mut corpo) = (String::new(), vec![]);
        for (i, (n, b)) in juntos.iter().enumerate() {
            indice += &format!("{n} {} ", corpo.len());
            corpo.extend_from_slice(b);
            corpo.push(b'\n');
            self.lugares.push((*n, Lugar::Junto(caixa, i as u16)));
        }
        let z = comprimir(&[indice.as_bytes(), &corpo].concat());
        let mut b = format!(
            "<</Type/ObjStm/N {}/First {}/Filter/FlateDecode/Length {}>>stream\n",
            juntos.len(),
            indice.len(),
            z.len()
        )
        .into_bytes();
        b.extend(z);
        b.extend(b"\nendstream");
        self.solto(caixa, &b)
    }

    /// Um objeto com conteúdo, já do jeito que deve ficar no arquivo.
    pub fn conteudo(&mut self, n: u32, mut ficha: Dictionary, dados: &[u8]) -> io::Result<()> {
        let cifrados;
        let mut dados = dados;
        if let Some(c) = self.cifra {
            let mut o = Object::Stream(Stream::new(ficha, dados.to_vec()));
            lopdf::encryption::encrypt_object(c, (n, 0), &mut o).map_err(interno)?;
            let Object::Stream(s) = o else {
                return Err(interno("a cifra mudou o tipo da peça"));
            };
            (ficha, cifrados) = (s.dict, s.content);
            dados = &cifrados;
        }
        ficha.set("Length", dados.len() as i64);
        self.lugares.push((n, Lugar::Solto(self.onde)));
        self.por(format!("{n} 0 obj\n").as_bytes())?;
        let mut b = vec![];
        Writer::write_object(&mut b, &Object::Dictionary(ficha))?;
        self.por(&b)?;
        self.por(b"stream\n")?;
        self.por(dados)?;
        self.por(b"\nendstream\nendobj\n")
    }

    /// Escreve o índice e devolve o destino e o tamanho final.
    pub fn terminar(mut self, mut raiz: Dictionary) -> io::Result<(W, u64)> {
        self.assentar()?;
        if let Some(c) = self.cifra {
            // A ficha da proteção é a única que não se cifra.
            let n = self.numero_novo();
            let mut b = vec![];
            Writer::write_object(&mut b, &Object::Dictionary(c.encode().map_err(interno)?))?;
            self.solto(n, &b)?;
            raiz.set("Encrypt", Object::Reference((n, 0)));
        }
        let (n, inicio) = (self.numero_novo(), self.onde);
        self.lugares.push((n, Lugar::Solto(inicio)));
        self.lugares.sort_unstable_by_key(|l| l.0);
        let mut linhas = vec![];
        let mut faixas = vec![0, 1];
        linhas.extend([0u8, 0, 0, 0, 0, 0, 0xFF, 0xFF]);
        for (n, l) in &self.lugares {
            let i = faixas.len() - 2;
            if i64::from(*n) == faixas[i] + faixas[i + 1] {
                faixas[i + 1] += 1;
            } else {
                faixas.extend([i64::from(*n), 1]);
            }
            let (tipo, a, b) = match *l {
                Lugar::Solto(onde) => (1, onde, 0),
                Lugar::Junto(caixa, i) => (2, u64::from(caixa), i),
            };
            linhas.push(tipo);
            linhas.extend(&a.to_be_bytes()[3..]);
            linhas.extend(b.to_be_bytes());
        }
        raiz.set("Type", Object::Name(b"XRef".to_vec()));
        raiz.set("Size", i64::from(n) + 1);
        let lista = |v: &[i64]| Object::Array(v.iter().map(|&n| Object::Integer(n)).collect());
        raiz.set("W", lista(&[1, 5, 2]));
        raiz.set("Index", lista(&faixas));
        raiz.set("Filter", Object::Name(b"FlateDecode".to_vec()));
        self.cifra = None;
        let z = comprimir(&linhas);
        self.conteudo(n, raiz, &z)?;
        self.por(format!("startxref\n{inicio}\n%%EOF\n").as_bytes())?;
        self.destino.flush()?;
        Ok((self.destino, self.onde))
    }
}

pub fn comprimir(b: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(b, 7)
}
