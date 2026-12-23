//! A tarefa de compactar: um PDF entra, e uma cópia menor sai na mesma pasta. O original nunca é alterado.
//!
//! O texto nativo continua texto. Só as imagens são refeitas, na resolução e na qualidade pedidas, e a estrutura é
//! escrita de novo, sem peças repetidas ou sem uso. "Achatar" troca cada página por um retrato dela, com o texto
//! invisível por baixo.

use crate::acordado::Acordado;
use crate::arquivos::{tranca, Arquivo, Estado};
use crate::camada::{cmap, mapa_da_fonte, Documento, INVISIVEL_TTF};
use crate::copia::{conferir_espaco, entregar, linhas, marcas, recusar_assinado, Provisorio};
use crate::erro::{erro, Erro, Resultado};
use crate::imagem::{abrir_jpeg, Pontos};
use crate::passeio::{achar, canais, filtros, Achados, Item, Papel};
use crate::pdf::{comprimir, nome, Escolha, Gravador, Pdf};
use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use tauri::{AppHandle, Emitter, State};

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Nivel {
    Leve,
    Recomendada,
    Extrema,
    /// Caber num tamanho.
    Teto,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    /// Só diminui o que passa da resolução do nível.
    Reduzir,
    /// Todas as páginas escaneadas na mesma resolução. Figuras no meio de texto nativo só diminuem.
    Igualar,
    /// Cada página vira uma imagem.
    Achatar,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Cor {
    Original,
    Cinza,
    Pb,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Opcoes {
    pub nivel: Nivel,
    /// Em MB, de 1.000.000 de bytes. Só vale com `Nivel::Teto`.
    pub teto: f64,
    pub modo: Modo,
    /// Só vale fora de `Modo::Reduzir`, em que a resolução é a do nível.
    pub dpi: u32,
    pub cor: Cor,
}

impl Opcoes {
    fn teto(&self) -> Option<u64> {
        (self.nivel == Nivel::Teto).then(|| (self.teto.clamp(0.1, 2000.0) * 1e6) as u64)
    }

    /// Resoluções e, em cada uma, qualidades a tentar, da melhor para a pior. Para na primeira que couber.
    fn degraus(&self) -> Vec<(u32, Vec<u8>)> {
        let (dpi, qualidades): (u32, &[u8]) = match self.nivel {
            Nivel::Leve => (300, &[80]),
            Nivel::Recomendada => (200, &[60]),
            Nivel::Extrema => (120, &[40]),
            Nivel::Teto => (300, &[75, 60, 45, 32]),
        };
        let dpi = match self.modo {
            Modo::Reduzir => dpi,
            _ => self.dpi.clamp(72, 600),
        };
        let mut v = vec![(dpi, qualidades.to_vec())];
        if self.nivel == Nivel::Teto {
            let menores: [(u32, &[u8]); 3] = [(200, &[45, 32]), (150, &[45, 32]), (120, &[40])];
            v.extend(
                menores
                    .iter()
                    .filter(|m| m.0 < dpi)
                    .map(|m| (m.0, m.1.to_vec())),
            );
        }
        if self.cor == Cor::Pb {
            // Preto e branco não tem qualidade a escolher, só resolução.
            v.iter_mut().for_each(|d| d.1.truncate(1));
        }
        v
    }
}

#[derive(Serialize, Default, Debug)]
pub struct Feito {
    /// Ausente quando a cópia não valeria a pena, e então nenhuma foi criada. `motivo` diz por quê.
    #[serde(skip)]
    pub caminho: Option<PathBuf>,
    /// "cabe": já cabia no teto. "igual": não dá para diminuir.
    pub motivo: Option<&'static str>,
    pub paginas: i32,
    pub antes: u64,
    pub depois: u64,
    /// Resolução e qualidade em que ficou. Zero quando nenhuma imagem precisou mudar.
    pub dpi: u32,
    pub qualidade: u8,
    /// Só com teto.
    pub coube: Option<bool>,
    /// Páginas escaneadas com menos resolução do que a pedida. Aumentar não recupera nitidez.
    pub abaixo: usize,
    /// Imagens que não foi possível refazer.
    pub intocadas: usize,
    pub era_pdfa: bool,
    pub nome_encurtado: bool,
}

/// Os bytes de uma imagem refeita e a ficha que os descreve.
type Refeita = (Vec<u8>, Dictionary);

/// Limita quantos pontos ficam abertos ao mesmo tempo, para imagens enormes não esgotarem a memória.
struct Vagas(Mutex<usize>, Condvar);
const PONTOS_JUNTOS: usize = 150_000_000;
struct Vaga<'a>(&'a Vagas, usize);

impl Vagas {
    fn pedir(&self, pontos: usize) -> Vaga<'_> {
        let n = pontos.min(PONTOS_JUNTOS);
        let mut usados = tranca(&self.0);
        while *usados + n > PONTOS_JUNTOS {
            usados = self.1.wait(usados).unwrap_or_else(|e| e.into_inner());
        }
        *usados += n;
        Vaga(self, n)
    }
}

impl Drop for Vaga<'_> {
    fn drop(&mut self) {
        *tranca(&self.0 .0) -= self.1;
        self.0 .1.notify_all();
    }
}

/// Como uma imagem vai para o resultado.
#[derive(Clone)]
enum Versao {
    Original,
    /// Guardada no rascunho: onde começa, quantos bytes e a ficha nova.
    Nova(u64, usize, Dictionary),
}

/// Uma volta por todas as imagens, numa resolução.
struct Rodada {
    /// Para cada imagem, uma versão por qualidade.
    versoes: Vec<Vec<Versao>>,
    /// Soma dos bytes de cada qualidade.
    totais: Vec<u64>,
}

struct Obra<'a> {
    pdf: Pdf,
    op: &'a Opcoes,
    /// O original aberto no PDFium, para retratar as páginas ao achatar.
    doc: Option<Mutex<Retratista<'a>>>,
    vagas: Vagas,
}

/// Reabre o documento de tempos em tempos, porque o PDFium guarda na memória toda imagem que abre.
struct Retratista<'a> {
    original: &'a Path,
    senha: Option<&'a str>,
    doc: Documento,
    usos: usize,
}

impl Retratista<'_> {
    fn retrato(&mut self, n: i32, w: usize, h: usize, cinza: bool) -> Resultado<Pontos> {
        self.usos += 1;
        if self.usos.is_multiple_of(16) {
            self.doc = Documento::abrir(self.original, self.senha)?;
        }
        self.doc.retrato(n, w, h, cinza)
    }
}

/// Uma página maior do que isto é retratada com menos pontos.
const MAIOR_FOLHA: f64 = 100_000_000.0;

impl Obra<'_> {
    /// Largura e altura que a imagem deve ter.
    fn medida(&self, i: &Item, dpi: u32) -> (usize, usize) {
        let alvo = f64::from(dpi);
        let em = |alvo: f64| i.lado.map(|l| (l * alvo).round().clamp(1.0, 60_000.0));
        if let Papel::Folha(_) = i.papel {
            let [w, h] = em(alvo);
            let k = (MAIOR_FOLHA / (w * h)).sqrt().min(1.0);
            return ((w * k) as usize, (h * k) as usize);
        }
        let tem = i.dpi();
        if self.op.modo == Modo::Igualar {
            let [w, h] = em(alvo);
            let perto = |a: f64, b: usize| (a - b as f64).abs() <= (a * 0.01).max(2.0);
            // Quem dá a nitidez a uma imagem recortada é o recorte, que tem a sua própria medida.
            let fundo = i.recortada && tem[0].max(tem[1]) < alvo;
            let figura = !i.escaneada && tem.iter().all(|t| *t < alvo);
            if fundo || figura || (perto(w, i.w) && perto(h, i.h)) {
                return (i.w, i.h);
            }
            return (w as usize, h as usize);
        }
        // Letras em preto e branco puro precisam de mais pontos, e ocupam pouco.
        let preto = i.um_bit || (self.op.cor == Cor::Pb && i.papel == Papel::Desenho);
        let alvo = if preto { alvo * 1.5 } else { alvo };
        if tem.iter().all(|t| *t <= alvo * 1.15) {
            return (i.w, i.h);
        }
        let [w, h] = em(alvo);
        ((w as usize).min(i.w), (h as usize).min(i.h))
    }

    fn peca(&self, i: &Item) -> Resultado<&Stream> {
        match self.pdf.peca(i.id) {
            Some(s) => Ok(s),
            None => erro("formato", "Uma imagem do arquivo sumiu."),
        }
    }

    fn bytes(&self, i: &Item) -> u64 {
        self.pdf
            .peca(i.id)
            .map_or(0, |s| self.pdf.bruto(s).len() as u64)
    }

    /// A imagem pode continuar com os bytes que tem, se compensar?
    fn aceita_original(&self, i: &Item, igual: bool) -> bool {
        let tamanho = igual || self.op.modo == Modo::Reduzir;
        let cor = i.papel != Papel::Desenho
            || i.um_bit
            || match self.op.cor {
                Cor::Original => true,
                Cor::Cinza => i.cinza,
                Cor::Pb => false,
            };
        tamanho && cor && !matches!(i.papel, Papel::Folha(_))
    }

    /// Refazer um JPEG sempre perde um pouco. Sem um ganho que se note, o original é melhor.
    fn limite(&self, original: usize) -> usize {
        match self.op.nivel {
            Nivel::Teto => original,
            _ => original / 10 * 9,
        }
    }

    /// Abre a imagem já na medida pedida. `None` se ninguém conseguiu abri-la. O segundo valor é a forma de cor.
    fn abrir(&self, i: &Item, w: usize, h: usize) -> Resultado<Option<(Pontos, Option<Object>)>> {
        if let (Papel::Folha(n), Some(doc)) = (i.papel, &self.doc) {
            let cinza = self.op.cor != Cor::Original;
            return Ok(Some((tranca(doc).retrato(n, w, h, cinza)?, None)));
        }
        let s = self.peca(i)?;
        let d = &s.dict;
        let cor = canais(&self.pdf, d);
        let simples = filtros(&self.pdf, d) == [b"DCTDecode"]
            && !d.has(b"Decode")
            && !d.has(b"DecodeParms")
            && cor.is_some();
        if simples && i.w * i.h < 80_000_000 {
            let p = abrir_jpeg(self.pdf.bruto(s), i.w, i.h).filter(|p| Some(p.canais) == cor);
            if let Some(p) = p {
                return Ok(Some((p.ajustar(w, h), d.get(b"ColorSpace").ok().cloned())));
            }
        }
        // Todas as outras: o PDFium desenha a imagem, sozinha, numa página do tamanho dela.
        let Ok(doc) = Documento::da_memoria(self.avulsa(i, s, w, h)?) else {
            return Ok(None);
        };
        let p = doc.retrato(0, w, h, i.cinza)?;
        // Se só sobrou o fundo, a imagem não abriu. É melhor não mexer nela.
        let fundo: &[u8] = match (i.papel, i.cinza) {
            (Papel::Recorte, _) => &[255],
            (_, true) => &p.dados[..1],
            _ => &p.dados[..3],
        };
        let vazia = p.dados.chunks_exact(p.canais).all(|c| c == fundo);
        Ok((!vazia).then_some((p, None)))
    }

    /// Um PDF de uma página só, com a imagem ocupando a folha toda.
    fn avulsa(&self, i: &Item, s: &Stream, w: usize, h: usize) -> Resultado<Vec<u8>> {
        const LIVRE: u32 = 6;
        let mut ficha = s.dict.clone();
        for c in [
            &b"SMask"[..],
            b"Mask",
            b"Alternates",
            b"Metadata",
            b"OC",
            b"StructParent",
            b"OPI",
        ] {
            ficha.remove(c);
        }
        let ficha = Object::Dictionary(ficha);
        let e = Escolha::nova(&self.pdf, &ficha, LIVRE);
        let mut g = Gravador::novo(vec![], LIVRE + e.ordem.len() as u32, None)?;
        let r = |n: u32| Object::Reference((n, 0));
        g.objeto(
            1,
            dictionary! { "Type" => "Catalog", "Pages" => r(2) }.into(),
        )?;
        g.objeto(
            2,
            dictionary! { "Type" => "Pages", "Count" => 1, "Kids" => vec![r(3)] }.into(),
        )?;
        let caixa: Vec<Object> = vec![0.into(), 0.into(), (w as i64).into(), (h as i64).into()];
        let recursos = dictionary! { "XObject" => dictionary! { "I" => r(5) } };
        g.objeto(
            3,
            dictionary! { "Type" => "Page", "Parent" => r(2), "MediaBox" => caixa, "Contents" => r(4), "Resources" => recursos }.into(),
        )?;
        // Um recorte é pintado de preto no branco.
        let fundo = if i.papel == Papel::Recorte {
            "0 g"
        } else {
            "0.6 0.3 0.6 rg 0 0 1 1 re f"
        };
        let c = format!("q {w} 0 0 {h} 0 0 cm {fundo} /I Do Q");
        g.conteudo(4, Dictionary::new(), c.as_bytes())?;
        let Object::Dictionary(ficha) = e.traduzir(&ficha) else {
            unreachable!("dicionário continua dicionário")
        };
        g.conteudo(5, ficha, self.pdf.bruto(s))?;
        self.levar(&e, &mut g, |_| false)?;
        Ok(g.terminar(dictionary! { "Root" => r(1) })?.0)
    }

    /// Copia para o arquivo novo as peças escolhidas, menos as que `depois` separa.
    fn levar<W: Write>(
        &self,
        e: &Escolha,
        g: &mut Gravador<W>,
        depois: impl Fn(ObjectId) -> bool,
    ) -> Resultado<()> {
        for &id in e.ordem.iter().filter(|id| !depois(**id)) {
            let n = e.numero(id).expect("toda peça escolhida tem número");
            match self.pdf.doc.get_object(id)? {
                Object::Stream(s) => {
                    let (ficha, dados) = enxuta(&self.pdf, s);
                    g.conteudo(n, e.traduzir_ficha(&ficha), &dados)?;
                }
                o => g.objeto(n, e.traduzir(o))?,
            }
        }
        Ok(())
    }

    /// As versões de uma imagem, uma para cada qualidade. `None`: fica como está.
    fn refazer(&self, i: &Item, dpi: u32, qualidades: &[u8]) -> Resultado<Option<Vec<Refeita>>> {
        let (w, h) = self.medida(i, dpi);
        let igual = (w, h) == (i.w, i.h);
        let aceita = self.aceita_original(i, igual);
        if let Papel::Folha(_) = i.papel {
        } else if igual && aceita && i.um_bit {
            let f = filtros(&self.pdf, &self.peca(i)?.dict);
            // Já está no melhor formato para preto e branco.
            if matches!(
                f.last().map(Vec::as_slice),
                Some(b"JBIG2Decode" | b"CCITTFaxDecode")
            ) {
                return Ok(None);
            }
        }
        let _vaga = self.vagas.pedir(i.w * i.h + w * h);
        let Some((mut p, mut cor)) = self.abrir(i, w, h)? else {
            return Ok(None);
        };
        let mut ficha = match i.papel {
            Papel::Folha(_) => dictionary! { "Type" => "XObject", "Subtype" => "Image" },
            _ => self.peca(i)?.dict.clone(),
        };
        for c in [
            &b"Decode"[..],
            b"DecodeParms",
            b"Filter",
            b"SMaskInData",
            b"Metadata",
            b"Alternates",
            b"OPI",
            b"ColorSpace",
            b"ImageMask",
        ] {
            ficha.remove(c);
        }
        ficha.set("Width", w as i64);
        ficha.set("Height", h as i64);
        ficha.set("BitsPerComponent", 8);
        let preto = self.op.cor == Cor::Pb && matches!(i.papel, Papel::Desenho | Papel::Folha(_));
        if i.um_bit || preto {
            // Na redução, os traços finos ficam cinza-claro. O corte um pouco acima da metade não os perde.
            let p = p.cinza();
            let b = p.g4(if i.um_bit { 144 } else { p.corte() });
            ficha.set("BitsPerComponent", 1);
            ficha.set("Filter", "CCITTFaxDecode");
            ficha.set(
                "DecodeParms",
                dictionary! { "K" => -1, "Columns" => w as i64, "Rows" => h as i64 },
            );
            if i.papel == Papel::Recorte {
                ficha.set("ImageMask", true);
            } else {
                ficha.set("ColorSpace", "DeviceGray");
            }
            return Ok(Some(vec![(b, ficha); qualidades.len()]));
        }
        if p.canais == 3 && (self.op.cor == Cor::Cinza || p.sem_cor()) {
            (p, cor) = (p.cinza(), None);
        }
        let padrao = if p.canais == 1 {
            "DeviceGray"
        } else {
            "DeviceRGB"
        };
        ficha.set("ColorSpace", cor.unwrap_or(padrao.into()));
        let mut saida = vec![];
        let exata = (i.papel == Papel::Alfa).then(|| p.exato());
        for &q in qualidades {
            let mut f = ficha.clone();
            // A transparência borrada deixa um halo em volta das letras, então a qualidade dela é sempre boa.
            let b = p.jpeg(if i.papel == Papel::Alfa { q.max(75) } else { q })?;
            match &exata {
                Some(e) if e.len() <= b.len() => {
                    f.set("Filter", "FlateDecode");
                    f.set(
                        "DecodeParms",
                        dictionary! { "Predictor" => 15, "Columns" => w as i64 },
                    );
                    saida.push((e.clone(), f));
                }
                _ => {
                    f.set("Filter", "DCTDecode");
                    saida.push((b, f));
                }
            }
        }
        Ok(Some(saida))
    }

    /// Refaz algumas imagens espalhadas pelo arquivo e calcula quanto ocupariam todas, em cada qualidade.
    fn amostra(&self, itens: &[Item], dpi: u32, qualidades: &[u8]) -> Resultado<Vec<u64>> {
        const DE_CADA: usize = 6;
        let area = |i: &Item| {
            let (w, h) = self.medida(i, dpi);
            (w * h) as f64
        };
        let mut somas = vec![0.0; qualidades.len()];
        // As de preto e branco puro e as outras se comportam de modo muito diferente.
        for um_bit in [true, false] {
            let mut grupo: Vec<&Item> = itens.iter().filter(|i| i.um_bit == um_bit).collect();
            if grupo.is_empty() {
                continue;
            }
            // As maiores são as que pesam. Entre elas, algumas do começo, do meio e do fim.
            let maior = grupo.iter().map(|i| area(i)).fold(0.0, f64::max);
            let total: f64 = grupo.iter().map(|i| area(i)).sum();
            let originais: u64 = grupo.iter().map(|i| self.bytes(i)).sum();
            grupo.retain(|i| area(i) >= maior * 0.3);
            let n = grupo.len().min(DE_CADA);
            let amostra: Vec<&Item> = (0..n)
                .map(|k| grupo[(2 * k + 1) * grupo.len() / (2 * n)])
                .collect();
            let feitas = std::thread::scope(|s| {
                let linhas: Vec<_> = amostra
                    .iter()
                    .map(|i| s.spawn(|| self.refazer(i, dpi, qualidades)))
                    .collect();
                linhas
                    .into_iter()
                    .map(|l| {
                        l.join()
                            .unwrap_or_else(|_| erro("outro", "Falha na previsão."))
                    })
                    .collect::<Resultado<Vec<_>>>()
            })?;
            for (q, soma) in somas.iter_mut().enumerate() {
                let (mut novos, mut pontos) = (0.0, 0.0);
                for (i, v) in amostra.iter().zip(&feitas) {
                    let original = self.bytes(i) as usize;
                    let aceita = self.aceita_original(i, self.medida(i, dpi) == (i.w, i.h));
                    novos += match v {
                        Some(v) if !aceita || v[q].0.len() < self.limite(original) => v[q].0.len(),
                        _ => original,
                    } as f64;
                    pontos += area(i);
                }
                let previsto = novos / pontos * total;
                let sempre_menor = self.op.modo == Modo::Reduzir && self.op.cor == Cor::Original;
                *soma += if sempre_menor {
                    previsto.min(originais as f64)
                } else {
                    previsto
                };
            }
        }
        Ok(somas.into_iter().map(|s| s as u64).collect())
    }

    /// Refaz todas as imagens numa resolução, em várias linhas de trabalho. As versões prontas vão para o rascunho.
    /// Quando a soma de uma qualidade passa de `cabe`, ela é abandonada, menos a última do último degrau.
    #[allow(clippy::too_many_arguments)]
    fn rodada(
        &self,
        itens: &[Item],
        dpi: u32,
        qualidades: &[u8],
        cabe: u64,
        ultima: bool,
        rascunho: &mut File,
        parar: &AtomicBool,
        avisar: &(dyn Fn(usize) + Sync),
    ) -> Resultado<Option<Rodada>> {
        struct Junta<'a> {
            arquivo: BufWriter<&'a mut File>,
            onde: u64,
            r: Rodada,
        }
        rascunho.set_len(0)?;
        rascunho.rewind()?;
        let junta = Mutex::new(Junta {
            arquivo: BufWriter::with_capacity(1 << 20, rascunho),
            onde: 0,
            r: Rodada {
                versoes: vec![vec![]; itens.len()],
                totais: vec![0; qualidades.len()],
            },
        });
        let falha: Mutex<Option<Erro>> = Mutex::new(None);
        let (proximo, prontos) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let desistir = AtomicBool::new(false);
        let trabalho = || -> Resultado<()> {
            loop {
                let n = proximo.fetch_add(1, Ordering::Relaxed);
                if n >= itens.len()
                    || parar.load(Ordering::Relaxed)
                    || desistir.load(Ordering::Relaxed)
                {
                    return Ok(());
                }
                let i = &itens[n];
                let novas = self.refazer(i, dpi, qualidades)?;
                let original = self.bytes(i) as usize;
                let (w, h) = self.medida(i, dpi);
                let aceita = novas.is_none() || self.aceita_original(i, (w, h) == (i.w, i.h));
                let mut j = tranca(&junta);
                let mut antes: Option<(usize, Versao)> = None;
                for q in 0..qualidades.len() {
                    let nova = novas.as_ref().map(|v| &v[q]);
                    let v = match nova {
                        Some((b, _)) if aceita && b.len() >= self.limite(original) => {
                            Versao::Original
                        }
                        None => Versao::Original,
                        Some((b, ficha)) => match &antes {
                            // Preto e branco: a mesma versão serve a todas as qualidades.
                            Some((k, v)) if novas.as_ref().is_some_and(|n| n[*k].0 == *b) => {
                                v.clone()
                            }
                            _ => {
                                let onde = j.onde;
                                j.arquivo.write_all(b)?;
                                j.onde += b.len() as u64;
                                Versao::Nova(onde, b.len(), ficha.clone())
                            }
                        },
                    };
                    j.r.totais[q] += match &v {
                        Versao::Original => original as u64,
                        Versao::Nova(_, t, _) => *t as u64,
                    };
                    if matches!(v, Versao::Nova(..)) {
                        antes = Some((q, v.clone()));
                    }
                    j.r.versoes[n].push(v);
                }
                // Nem a pior qualidade cabe mais: não adianta terminar esta volta.
                if !ultima && j.r.totais.iter().all(|t| *t > cabe) {
                    desistir.store(true, Ordering::Relaxed);
                }
                drop(j);
                avisar(prontos.fetch_add(1, Ordering::Relaxed) + 1);
            }
        };
        std::thread::scope(|s| {
            for _ in 0..linhas(itens.len() as i32) {
                s.spawn(|| {
                    if let Err(e) = trabalho() {
                        desistir.store(true, Ordering::Relaxed);
                        tranca(&falha).get_or_insert(e);
                    }
                });
            }
        });
        if let Some(e) = tranca(&falha).take() {
            return Err(e);
        }
        let mut j = junta.into_inner().unwrap_or_else(|e| e.into_inner());
        j.arquivo.flush()?;
        Ok((!desistir.load(Ordering::Relaxed)).then_some(j.r))
    }
}

/// Uma peça que não é imagem, ou imagem que fica como está, comprimida se ainda não estava.
fn enxuta<'a>(pdf: &'a Pdf, s: &'a Stream) -> (Cow<'a, Dictionary>, Cow<'a, [u8]>) {
    let bruto = pdf.bruto(s);
    let como_esta = (Cow::Borrowed(&s.dict), Cow::Borrowed(bruto));
    // Os metadados ficam à vista, para que outros programas os achem sem abrir o PDF.
    if nome(&s.dict, b"Type") == b"Metadata" || bruto.len() < 64 {
        return como_esta;
    }
    let f = filtros(pdf, &s.dict);
    let aberto = if f.is_empty() && !s.dict.has(b"Filter") {
        Cow::Borrowed(bruto)
    } else {
        let antigos: [&[u8]; 4] = [
            b"LZWDecode",
            b"ASCII85Decode",
            b"ASCIIHexDecode",
            b"RunLengthDecode",
        ];
        let velho = f.iter().any(|f| antigos.contains(&f.as_slice()))
            && f.iter()
                .all(|f| f == b"FlateDecode" || antigos.contains(&f.as_slice()));
        let aberto = if velho { pdf.aberto(s) } else { vec![] };
        if aberto.is_empty() {
            return como_esta;
        }
        Cow::Owned(aberto)
    };
    let z = comprimir(&aberto);
    if z.len() >= bruto.len() {
        return como_esta;
    }
    let mut d = s.dict.clone();
    d.remove(b"DecodeParms");
    d.set("Filter", "FlateDecode");
    (Cow::Owned(d), Cow::Owned(z))
}

/// Tira o que só serve ao programa que criou o PDF: miniaturas das páginas e rascunhos de edição.
fn limpar(pdf: &mut Pdf, paginas: &[ObjectId]) {
    for id in paginas {
        if let Ok(d) = pdf.doc.get_dictionary_mut(*id) {
            d.remove(b"Thumb");
            d.remove(b"PieceInfo");
        }
    }
    if let Ok(c) = pdf.doc.catalog_mut() {
        c.remove(b"PieceInfo");
    }
}

/// Troca o conteúdo de cada página por uma imagem, ainda por fazer, e pelo texto invisível.
/// Links e marcadores continuam. Grifos, carimbos e campos preenchidos passam a fazer parte da imagem.
fn achatar(
    pdf: &mut Pdf,
    doc: &Documento,
    paginas: &[ObjectId],
    parar: &AtomicBool,
) -> Resultado<Vec<Item>> {
    let com = |mut d: Dictionary, b: &[u8]| {
        d.set("Filter", "FlateDecode");
        Stream::new(d, comprimir(b))
    };
    let r = Object::Reference;
    let arquivo = com(
        dictionary! { "Length1" => INVISIVEL_TTF.len() as i64 },
        INVISIVEL_TTF,
    );
    let arquivo = pdf.doc.add_object(arquivo);
    let mapa = pdf.doc.add_object(com(Dictionary::new(), &mapa_da_fonte()));
    let nomes = pdf
        .doc
        .add_object(com(Dictionary::new(), cmap().as_bytes()));
    let caixa: Vec<Object> = [0, 0, 500, 1000].map(Object::Integer).into();
    let ficha = pdf.doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => "GlyphLessFont", "Flags" => 5, "FontBBox" => caixa,
        "ItalicAngle" => 0, "Ascent" => 1000, "Descent" => -1, "CapHeight" => 1000, "StemV" => 80, "FontFile2" => r(arquivo),
    });
    let sistema = dictionary! {
        "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0,
    };
    let filha = pdf.doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "GlyphLessFont", "CIDSystemInfo" => sistema,
        "CIDToGIDMap" => r(mapa), "DW" => 500, "FontDescriptor" => r(ficha),
    });
    let fonte = pdf.doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "GlyphLessFont", "Encoding" => "Identity-H",
        "DescendantFonts" => vec![r(filha)], "ToUnicode" => r(nomes),
    });
    // Letras e imagens que as páginas herdavam não servem mais.
    for o in pdf.doc.objects.values_mut() {
        if let Object::Dictionary(d) = o {
            if nome(d, b"Type") == b"Pages" {
                d.remove(b"Resources");
            }
        }
    }
    let mut itens = vec![];
    for (n, id) in paginas.iter().enumerate() {
        if parar.load(Ordering::Relaxed) {
            break;
        }
        let n = n as i32;
        let (w, h) = doc.tamanho(n)?;
        let (lugar, texto) = doc.achatada(n)?;
        let imagem = pdf.doc.add_object(Stream::new(
            // A largura de mentira só serve para que duas folhas por fazer não pareçam repetidas.
            dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => n + 1 },
            vec![],
        ));
        let conta: String = lugar.iter().map(|v| format!("{v:.4} ")).collect();
        let c = [&texto[..], format!("q {conta}cm /Folha Do Q\n").as_bytes()].concat();
        let conteudo = pdf.doc.add_object(com(Dictionary::new(), &c));
        // Só os links continuam vivos.
        let notas = pdf
            .doc
            .get_dictionary(*id)?
            .get(b"Annots")
            .and_then(|o| pdf.doc.dereference(o));
        let links: Vec<Object> = match notas {
            Ok((_, Object::Array(v))) => {
                let link =
                    |o: &&Object| pdf.ficha(o).is_some_and(|d| nome(d, b"Subtype") == b"Link");
                v.iter().filter(link).cloned().collect()
            }
            _ => vec![],
        };
        let d = pdf.doc.get_dictionary_mut(*id)?;
        for c in [
            &b"Annots"[..],
            b"B",
            b"Group",
            b"StructParents",
            b"Tabs",
            b"AA",
        ] {
            d.remove(c);
        }
        if !links.is_empty() {
            d.set("Annots", links);
        }
        d.set("Contents", r(conteudo));
        d.set(
            "Resources",
            dictionary! { "Font" => dictionary! { "RatoOCR" => r(fonte) }, "XObject" => dictionary! { "Folha" => r(imagem) } },
        );
        itens.push(Item::folha(n, imagem, w, h));
    }
    if let Ok(c) = pdf.doc.catalog_mut() {
        for chave in [
            &b"AcroForm"[..],
            b"StructTreeRoot",
            b"MarkInfo",
            b"OCProperties",
            b"Threads",
            b"SpiderInfo",
        ] {
            c.remove(chave);
        }
    }
    Ok(itens)
}

/// O que esperar da compactação, sem fazê-la.
#[derive(Serialize, Default, Debug)]
pub struct Previsao {
    pub paginas: i32,
    pub assinado: bool,
    pub antes: u64,
    /// Por alto, a partir de algumas imagens.
    pub depois: u64,
    /// A menor e a maior resolução das páginas escaneadas. Vazio se não há nenhuma.
    pub resolucoes: Option<[u32; 2]>,
    pub escaneadas: usize,
    /// Só com teto.
    pub coube: Option<bool>,
}

fn prever(
    original: &Path,
    senha: Option<&str>,
    temporarios: &Path,
    op: &Opcoes,
) -> Resultado<Previsao> {
    let doc = Documento::abrir(original, senha)?;
    let antes = fs::metadata(original)?.len();
    let mut p = Previsao {
        paginas: doc.paginas(),
        assinado: marcas(original)?.assinado || doc.assinado(),
        antes,
        depois: antes,
        ..Previsao::default()
    };
    if p.assinado {
        return Ok(p);
    }
    let teto = op.teto();
    let so_diminuir = op.modo == Modo::Reduzir && op.cor == Cor::Original;
    if so_diminuir && teto.is_some_and(|t| antes <= t) {
        p.coube = Some(true);
        return Ok(p);
    }
    fs::create_dir_all(temporarios)?;
    let mut pdf = abrir_por_dentro(original, senha, &doc, temporarios)?;
    let paginas: Vec<ObjectId> = pdf.doc.page_iter().collect();
    limpar(&mut pdf, &paginas);
    let Achados {
        mut itens, folhas, ..
    } = achar(&pdf, &paginas);
    let dpis: Vec<f64> = folhas.iter().flatten().copied().collect();
    p.escaneadas = dpis.len();
    if let Some(maior) = dpis.iter().copied().reduce(f64::max) {
        let menor = dpis.iter().copied().fold(maior, f64::min);
        p.resolucoes = Some([menor.round() as u32, maior.round() as u32]);
    }
    let escolha = Escolha::nova(&pdf, &pdf.doc.trailer.clone().into(), 1);
    let ficam: HashSet<ObjectId> = escolha.ordem.iter().copied().collect();
    let imagens: HashSet<ObjectId> = itens.iter().map(|i| i.id).collect();
    // O que não é imagem ocupa quase o mesmo que antes. Nunca mais do que o arquivo todo menos as imagens.
    let peso = |id: &ObjectId| pdf.peca(*id).map_or(40, |s| pdf.bruto(s).len() as u64 + 90);
    let mut resto: u64 = escolha
        .ordem
        .iter()
        .filter(|id| !imagens.contains(id))
        .map(peso)
        .sum();
    itens.retain(|i| ficam.contains(&i.id));
    let mut retratista = None;
    if op.modo == Modo::Achatar {
        itens.clear();
        for n in 0..p.paginas {
            let (w, h) = doc.tamanho(n)?;
            itens.push(Item::folha(n, (0, 0), w, h));
        }
        // As fontes saem, e entra o texto invisível.
        resto = p.paginas as u64 * 2_500 + 20_000;
        retratista = Some(Mutex::new(Retratista {
            original,
            senha,
            doc,
            usos: 0,
        }));
    }
    let obra = Obra {
        pdf,
        op,
        doc: retratista,
        vagas: Vagas(Mutex::new(0), Condvar::new()),
    };
    let sem_mexer = resto + itens.iter().map(|i| obra.bytes(i)).sum::<u64>();
    let cabe = |n: u64| teto.is_none_or(|t| n <= t);
    if teto.is_some() && so_diminuir && cabe(sem_mexer) {
        (p.depois, p.coube) = (sem_mexer, Some(true));
        return Ok(p);
    }
    'degraus: for (dpi, qualidades) in op.degraus() {
        let somas = obra.amostra(&itens, dpi, &qualidades)?;
        for soma in somas {
            p.depois = resto + soma;
            p.coube = teto.map(|_| cabe(p.depois));
            if cabe(p.depois) {
                break 'degraus;
            }
        }
    }
    Ok(p)
}

/// Abre o PDF por dentro. Se ele estiver mal montado, o PDFium o escreve de novo, em Temporários, e vale essa versão.
fn abrir_por_dentro(
    original: &Path,
    senha: Option<&str>,
    doc: &Documento,
    temporarios: &Path,
) -> Resultado<Pdf> {
    let serve = |p: &Pdf| p.doc.page_iter().count() == doc.paginas() as usize;
    match Pdf::abrir(original, senha, temporarios) {
        Ok(p) if serve(&p) => return Ok(p),
        Err(e) if !matches!(e.codigo, "formato" | "senha") => return Err(e),
        _ => {}
    }
    let refeito = Provisorio::em(temporarios, "refeito");
    doc.regravar(BufWriter::new(File::create(&refeito.0)?))?;
    match Pdf::abrir(&refeito.0, senha, temporarios) {
        Ok(p) if serve(&p) => Ok(p),
        _ => erro(
            "protegido",
            "Este PDF foi montado de um jeito que o app não consegue compactar com segurança. Não mexi nele.",
        ),
    }
}

fn cancelado<T>() -> Resultado<T> {
    erro("cancelado", "Cancelado. O original está intacto.")
}

/// `avisar`: imagens prontas, total e resolução que está sendo tentada.
fn fazer(
    original: &Path,
    senha: Option<&str>,
    temporarios: &Path,
    op: &Opcoes,
    parar: &AtomicBool,
    avisar: &(dyn Fn(usize, usize, u32) + Sync),
) -> Resultado<Feito> {
    let doc = Documento::abrir(original, senha)?;
    let marcas = marcas(original)?;
    if marcas.assinado || doc.assinado() {
        return recusar_assinado();
    }
    let antes = fs::metadata(original)?.len();
    let mut feito = Feito {
        paginas: doc.paginas(),
        antes,
        depois: antes,
        era_pdfa: marcas.pdfa,
        ..Feito::default()
    };
    let teto = op.teto();
    if op.modo == Modo::Reduzir && op.cor == Cor::Original && teto.is_some_and(|t| antes <= t) {
        feito.motivo = Some("cabe");
        feito.coube = Some(true);
        return Ok(feito);
    }
    fs::create_dir_all(temporarios)?;
    // Uma cópia do original, o rascunho e o resultado.
    let pasta = original.parent().unwrap_or(original);
    conferir_espaco(antes * 3, [temporarios, pasta])?;
    let mut pdf = abrir_por_dentro(original, senha, &doc, temporarios)?;
    let paginas: Vec<ObjectId> = pdf.doc.page_iter().collect();
    limpar(&mut pdf, &paginas);
    let Achados {
        mut itens,
        mut intocadas,
        folhas,
    } = achar(&pdf, &paginas);
    let mut retratista = None;
    if op.modo == Modo::Achatar {
        itens = achatar(&mut pdf, &doc, &paginas, parar)?;
        intocadas = 0;
        retratista = Some(Mutex::new(Retratista {
            original,
            senha,
            doc: Documento::abrir(original, senha)?,
            usos: 0,
        }));
    }
    feito.intocadas = intocadas;
    let obra = Obra {
        pdf,
        op,
        doc: retratista,
        vagas: Vagas(Mutex::new(0), Condvar::new()),
    };
    if parar.load(Ordering::Relaxed) {
        return cancelado();
    }

    // Primeiro tudo o que não é imagem. O que sobra do teto é o que as imagens podem ocupar.
    let mut raiz = Dictionary::new();
    for c in [&b"Root"[..], b"Info", b"ID"] {
        if let Ok(v) = obra.pdf.doc.trailer.get(c) {
            raiz.set(c, v.clone());
        }
    }
    let raiz = Object::Dictionary(raiz);
    let escolha = Escolha::nova(&obra.pdf, &raiz, 1);
    let ficam: HashSet<ObjectId> = escolha.ordem.iter().copied().collect();
    itens.retain(|i| ficam.contains(&i.id));
    let das_imagens: HashMap<ObjectId, usize> =
        itens.iter().enumerate().map(|(n, i)| (i.id, n)).collect();
    let resultado = Provisorio::em(temporarios, "compactado");
    let saida = BufWriter::with_capacity(1 << 20, File::create(&resultado.0)?);
    let cifra = obra.pdf.doc.encryption_state.as_ref();
    let mut g = Gravador::novo(saida, escolha.ordem.len() as u32 + 1, cifra)?;
    obra.levar(&escolha, &mut g, |id| das_imagens.contains_key(&id))?;
    g.assentar()?;
    // A ficha de cada imagem, o índice e a proteção, por alto e para mais.
    let resto = g.tamanho() + itens.len() as u64 * 450 + escolha.ordem.len() as u64 * 8 + 3_000;

    let rascunho = Provisorio::em(temporarios, "rascunho");
    let mut arquivo = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&rascunho.0)?;
    let degraus = op.degraus();
    let cabe = teto.map_or(u64::MAX, |t| t.saturating_sub(resto));
    let sem_mexer: u64 = itens.iter().map(|i| obra.bytes(i)).sum();
    let mut escolhidas: Vec<Versao> = vec![Versao::Original; itens.len()];
    // Se basta arrumar a estrutura, nenhuma imagem perde nada.
    let basta =
        teto.is_some() && op.modo == Modo::Reduzir && op.cor == Cor::Original && sem_mexer <= cabe;
    feito.coube = teto.map(|_| basta || itens.is_empty() && cabe > 0);
    if !basta && !itens.is_empty() {
        for (n, (dpi, qualidades)) in degraus.iter().enumerate() {
            let ultima = n + 1 == degraus.len();
            avisar(0, itens.len(), *dpi);
            let r = obra.rodada(
                &itens,
                *dpi,
                qualidades,
                cabe,
                ultima,
                &mut arquivo,
                parar,
                &|p| avisar(p, itens.len(), *dpi),
            )?;
            if parar.load(Ordering::Relaxed) {
                return cancelado();
            }
            let Some(r) = r else { continue };
            let q = r.totais.iter().position(|t| *t <= cabe);
            if q.is_none() && !ultima {
                continue;
            }
            feito.coube = teto.map(|_| q.is_some());
            let q = q.unwrap_or(qualidades.len() - 1);
            escolhidas = r
                .versoes
                .into_iter()
                .map(|mut v| v.swap_remove(q))
                .collect();
            if escolhidas.iter().any(|v| matches!(v, Versao::Nova(..))) {
                (feito.dpi, feito.qualidade) = (*dpi, qualidades[q]);
            }
            break;
        }
    }
    let pedido = if op.modo == Modo::Reduzir {
        0
    } else {
        feito.dpi
    };
    let baixa = |d: &&Option<f64>| d.is_some_and(|d| d < f64::from(pedido) * 0.95);
    feito.abaixo = folhas.iter().filter(baixa).count();

    for &id in &escolha.ordem {
        let Some(&n) = das_imagens.get(&id) else {
            continue;
        };
        let numero = escolha.numero(id).expect("toda peça escolhida tem número");
        match &escolhidas[n] {
            Versao::Original => {
                let (ficha, dados) = enxuta(&obra.pdf, obra.peca(&itens[n])?);
                g.conteudo(numero, escolha.traduzir_ficha(&ficha), &dados)?;
            }
            Versao::Nova(onde, tamanho, ficha) => {
                let mut dados = vec![0; *tamanho];
                arquivo.seek(SeekFrom::Start(*onde))?;
                arquivo.read_exact(&mut dados)?;
                g.conteudo(numero, escolha.traduzir_ficha(ficha), &dados)?;
            }
        }
    }
    let Object::Dictionary(raiz) = escolha.traduzir(&raiz) else {
        unreachable!("dicionário continua dicionário")
    };
    let (saida, depois) = g.terminar(raiz)?;
    let saida = saida.into_inner().map_err(|e| e.into_error())?;
    saida.sync_all()?;
    drop(saida);
    feito.depois = depois;
    if let Some(t) = teto {
        feito.coube = Some(depois <= t);
    }
    let mudou =
        feito.dpi > 0 && op.modo != Modo::Reduzir || op.cor != Cor::Original && feito.dpi > 0;
    if !mudou && depois >= antes / 100 * 99 {
        feito.motivo = Some("igual");
        return Ok(feito);
    }
    if parar.load(Ordering::Relaxed) {
        return cancelado();
    }
    conferir(&doc, &resultado.0, senha, op)?;
    let (caminho, cortou) = entregar(&resultado.0, original, " (compactado)", "pdf")?;
    feito.caminho = Some(caminho);
    feito.nome_encurtado = cortou;
    Ok(feito)
}

/// Dois retratos pequenos mostram a mesma página?
fn parecidas(a: &[u8], b: &[u8], preto: bool) -> bool {
    let n = a.len() as f64;
    let media = |v: &[u8]| v.iter().map(|v| f64::from(*v)).sum::<f64>() / n;
    if !preto {
        let longe: u64 = a
            .iter()
            .zip(b)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        return longe as f64 / n < 10.0;
    }
    // Em preto e branco os tons mudam muito. O que conta é o escuro continuar nos mesmos lugares.
    let (ma, mb) = (media(a), media(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (f64::from(*x) - ma, f64::from(*y) - mb);
        (ab, aa, bb) = (ab + x * y, aa + x * x, bb + y * y);
    }
    // Página quase lisa, antes ou depois, não tem o que comparar.
    aa / n < 60.0 || bb / n < 60.0 || ab > 0.25 * (aa * bb).sqrt()
}

/// Abre o resultado e compara com o original: as mesmas páginas, com o mesmo texto e o mesmo desenho (até oito delas).
fn conferir(
    antes: &Documento,
    resultado: &Path,
    senha: Option<&str>,
    op: &Opcoes,
) -> Resultado<()> {
    let ruim = |porque: String| {
        eprintln!("compactação recusada: {porque}");
        erro(
            "outro",
            "O resultado saiu com defeito e foi descartado. O original está intacto.",
        )
    };
    let Ok(depois) = Documento::abrir(resultado, senha) else {
        return ruim("não abre".into());
    };
    let total = antes.paginas();
    if depois.paginas() != total {
        return ruim(format!("{} páginas em vez de {total}", depois.paginas()));
    }
    let passo = (total as usize).div_ceil(7);
    for n in (0..total).step_by(passo).chain([total - 1]) {
        let ((w, h), (w2, h2)) = (antes.tamanho(n)?, depois.tamanho(n)?);
        if (w - w2).abs() > 1.0 || (h - h2).abs() > 1.0 {
            return ruim(format!("página {n} mudou de tamanho"));
        }
        // Página minúscula não é ampliada: de perto, qualquer imagem difere do desenho.
        let k = (500.0 / w.max(h)).min(1.0);
        let (w, h) = ((w * k).ceil() as usize, (h * k).ceil() as usize);
        // Em quadrinhos de 4 x 4, para que uma letra deslocada por meio ponto não conte como diferença.
        let olhar = |d: &Documento| Ok::<_, Erro>(d.retrato(n, w, h, true)?.juntar(4));
        let (a, b) = (olhar(antes)?, olhar(&depois)?);
        if !parecidas(&a.dados, &b.dados, op.cor == Cor::Pb) {
            return ruim(format!("página {n} ficou diferente"));
        }
        let (a, b) = (antes.quantas_letras(n)?, depois.quantas_letras(n)?);
        // Ao achatar, o texto é escrito de novo, e um sinal ou outro sem letra correspondente pode ficar de fora.
        if if op.modo == Modo::Achatar {
            b * 10 < a * 9
        } else {
            a != b
        } {
            return ruim(format!("página {n}: {b} letras em vez de {a}"));
        }
    }
    Ok(())
}

/// O resultado, como a tela o recebe.
#[derive(Serialize)]
pub struct Resposta {
    #[serde(flatten)]
    feito: Feito,
    /// A cópia nova, já na lista.
    arquivo: Option<Arquivo>,
}

#[tauri::command(async)]
pub fn prever_compactacao(estado: State<Estado>, id: u32, opcoes: Opcoes) -> Resultado<Previsao> {
    let (c, s) = estado.caminho(id)?;
    prever(&c, s.as_deref(), &estado.temporarios(), &opcoes)
}

/// Um arquivo por vez. O andamento chega à tela pelo aviso "compactar": imagens prontas, total e resolução tentada.
#[tauri::command(async)]
pub fn compactar(
    app: AppHandle,
    estado: State<Estado>,
    id: u32,
    opcoes: Opcoes,
) -> Resultado<Resposta> {
    let (c, s) = estado.caminho(id)?;
    let _tarefa = estado.ocupar(&c)?;
    let _acordado = Acordado::novo();
    let avisar = |prontas: usize, total: usize, dpi: u32| {
        let _ = app.emit("compactar", (prontas, total, dpi));
    };
    let mut feito = fazer(
        &c,
        s.as_deref(),
        &estado.temporarios(),
        &opcoes,
        estado.parar(),
        &avisar,
    )?;
    let arquivo = feito
        .caminho
        .take()
        .and_then(|c| estado.incluir_resultado(id, c));
    Ok(Resposta { feito, arquivo })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::{pdf, Pasta};
    use lopdf::{Document, EncryptionState, EncryptionVersion, Permissions};

    /// Uma folha escaneada inventada: papel com linhas escuras, uma mancha colorida e um pouco de grão.
    fn foto(w: usize, h: usize, semente: usize) -> Pontos {
        let mut dados = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x * 200 / w, y * 280 / h);
                let letra = fy % 14 < 4
                    && (fx * 7 + fy / 14 * 31 + semente * 13) % 11 < 5
                    && (20..180).contains(&fx);
                let grao = ((x * 7919 + y * 104_729 + semente) % 17) as u8;
                let mancha = (fx as i32 - 150).pow(2) + (fy as i32 - 230).pow(2) < 700;
                dados.extend(match (letra, mancha) {
                    (true, _) => [30 + grao; 3],
                    (_, true) => [200, 60 + grao, 60],
                    _ => [235 + grao; 3],
                });
            }
        }
        Pontos {
            w,
            h,
            canais: 3,
            dados,
        }
    }

    /// Uma página por resolução, cada uma com a sua foto, e no fim uma página de texto nativo com cem linhas.
    fn escaneado(dpis: &[usize]) -> Document {
        let mut d = Document::with_version("1.5");
        let raiz = d.new_object_id();
        let fonte = d.add_object(
            dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" },
        );
        let mut filhas: Vec<Object> = vec![];
        for (n, dpi) in dpis.iter().enumerate() {
            let (w, h) = (200 * dpi / 72, 280 * dpi / 72);
            let ficha = dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64,
                "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode"
            };
            let imagem = d.add_object(Stream::new(ficha, foto(w, h, n).jpeg(95).unwrap()));
            let conteudo = format!("q 200 0 0 280 0 0 cm /Foto Do Q BT 3 Tr /F 12 Tf 20 200 Td (folha numero {n}) Tj ET");
            let conteudo = d.add_object(Stream::new(dictionary! {}, conteudo.into_bytes()));
            filhas.push(d.add_object(dictionary! {
                "Type" => "Page", "Parent" => raiz, "Contents" => conteudo,
                "Resources" => dictionary! { "XObject" => dictionary! { "Foto" => imagem }, "Font" => dictionary! { "F" => fonte } }
            }).into());
        }
        let texto = "BT /F 10 Tf 20 200 Td (texto nativo) Tj ET\n".repeat(100);
        let conteudo = d.add_object(Stream::new(dictionary! {}, texto.into_bytes()));
        filhas.push(
            d.add_object(dictionary! {
                "Type" => "Page", "Parent" => raiz, "Contents" => conteudo,
                "Resources" => dictionary! { "Font" => dictionary! { "F" => fonte } }
            })
            .into(),
        );
        let quantas = filhas.len() as i64;
        d.objects.insert(raiz, dictionary! {
            "Type" => "Pages", "Kids" => filhas, "Count" => quantas, "MediaBox" => vec![0.into(), 0.into(), 200.into(), 280.into()]
        }.into());
        let catalogo = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => raiz });
        d.trailer.set("Root", catalogo);
        d.trailer.set(
            "ID",
            vec![
                Object::string_literal("rato"),
                Object::string_literal("rato"),
            ],
        );
        d
    }

    fn op(nivel: &str, teto: f64, modo: &str, dpi: u32, cor: &str) -> Opcoes {
        serde_json::from_value(serde_json::json!({ "nivel": nivel, "teto": teto, "modo": modo, "dpi": dpi, "cor": cor })).unwrap()
    }

    fn faz(p: &Pasta, nome: &str, senha: Option<&str>, op: &Opcoes) -> Resultado<Feito> {
        let t = p.0.join("Temporários");
        let antes = fs::read(p.0.join(nome)).unwrap();
        let r = fazer(
            &p.0.join(nome),
            senha,
            &t,
            op,
            &AtomicBool::new(false),
            &|_, _, _| {},
        );
        assert!(
            fs::read(p.0.join(nome)).unwrap() == antes,
            "o original mudou"
        );
        assert_eq!(fs::read_dir(&t).map_or(0, |d| d.count()), 0, "sobrou lixo");
        r
    }

    /// Resolução de cada folha escaneada do resultado e quantas letras cada página tem.
    fn olha(c: &Path, senha: Option<&str>) -> (Vec<u32>, Vec<usize>) {
        let doc = Documento::abrir(c, senha).unwrap();
        let t = std::env::temp_dir();
        let p = Pdf::abrir(c, senha, &t).unwrap();
        let ids: Vec<ObjectId> = p.doc.page_iter().collect();
        let folhas = achar(&p, &ids).folhas;
        (
            folhas.iter().flatten().map(|d| d.round() as u32).collect(),
            (0..doc.paginas())
                .map(|n| doc.quantas_letras(n).unwrap())
                .collect(),
        )
    }

    #[test]
    fn origem_mista_sai_toda_no_dpi_pedido() {
        let p = Pasta::nova("mista");
        escaneado(&[100, 150, 300, 400])
            .save(p.0.join("Autos.pdf"))
            .unwrap();
        let (antes, letras) = olha(&p.0.join("Autos.pdf"), None);
        assert_eq!(antes, [100, 150, 300, 400]);
        let f = faz(
            &p,
            "Autos.pdf",
            None,
            &op("recomendada", 5.0, "igualar", 200, "original"),
        )
        .unwrap();
        let c = f.caminho.clone().unwrap();
        assert_eq!(c, p.0.join("Autos (compactado).pdf"));
        assert_eq!(olha(&c, None), (vec![200; 4], letras.clone()));
        assert_eq!((f.abaixo, f.dpi, f.paginas), (2, 200, 5));
        // Sem pedir o mesmo DPI, as folhas só baixam.
        let f = faz(
            &p,
            "Autos.pdf",
            None,
            &op("recomendada", 5.0, "reduzir", 300, "original"),
        )
        .unwrap();
        let c = f.caminho.clone().unwrap();
        assert_eq!(c, p.0.join("Autos (compactado) (2).pdf"));
        assert_eq!(olha(&c, None), (vec![100, 150, 200, 200], letras.clone()));
        assert!(f.depois < f.antes && f.depois == fs::metadata(&c).unwrap().len());
        // Achatar transforma também a página nativa em imagem, e o texto continua lá.
        let f = faz(
            &p,
            "Autos.pdf",
            None,
            &op("recomendada", 5.0, "achatar", 150, "cinza"),
        )
        .unwrap();
        assert_eq!(olha(&f.caminho.unwrap(), None), (vec![150; 5], letras));
    }

    #[test]
    fn achatar_guarda_o_texto_deitado_e_de_cabeca_para_baixo() {
        let p = Pasta::nova("deitado");
        let mut d = escaneado(&[]);
        let (_, pagina) = d.get_pages().into_iter().next().unwrap();
        let c = "BT /F 9 Tf 0 1 -1 0 60 30 Tm (Texto que sobe) Tj ET BT /F 9 Tf 0 -1 1 0 90 200 Tm (Texto que desce) Tj ET \
                 BT /F 9 Tf -1 0 0 -1 180 250 Tm (De ponta cabeca) Tj ET BT /F 9 Tf 1 0 0.3 1 100 20 Tm (Letra inclinada) Tj ET";
        let c = d.add_object(Stream::new(dictionary! {}, c.as_bytes().to_vec()));
        d.get_dictionary_mut(pagina).unwrap().set("Contents", c);
        d.save(p.0.join("Mapa.pdf")).unwrap();
        let f = faz(
            &p,
            "Mapa.pdf",
            None,
            &op("recomendada", 5.0, "achatar", 200, "original"),
        )
        .unwrap();
        let doc = Documento::abrir(&f.caminho.unwrap(), None).unwrap();
        let (_, texto) = doc.achatada(0).unwrap();
        let (_, original) = Documento::abrir(&p.0.join("Mapa.pdf"), None)
            .unwrap()
            .achatada(0)
            .unwrap();
        // Onze palavras, cada uma inteira e no mesmo lugar e direção de antes.
        // De cada palavra: as letras, para onde ela corre e onde começa. Em ordem de letras, porque o PDFium pode
        // devolver as palavras em outra ordem quando a linha está de ponta-cabeça.
        let partes = |t: &[u8]| {
            let t = String::from_utf8_lossy(t).into_owned();
            let mut v = vec![];
            for l in t.lines().filter(|l| l.ends_with("Tj")) {
                let (conta, letras) = l.split_once(" Tm<").unwrap();
                let n: Vec<f64> = conta.split(' ').map(|n| n.parse().unwrap()).collect();
                let passo = n[0].hypot(n[1]);
                let letras = letras
                    .trim_end_matches(">Tj")
                    .trim_end_matches("0020")
                    .to_owned();
                v.push((letras, [n[0] / passo, n[1] / passo, n[4], n[5]]));
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v
        };
        let (a, b) = (partes(&original), partes(&texto));
        assert_eq!((a.len(), b.len()), (11, 11), "{a:?}");
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(a.0, b.0);
            assert!(
                a.1.iter().zip(b.1).all(|(a, b)| (a - b).abs() < 1.0),
                "{a:?} {b:?}"
            );
        }
        let direcoes: HashSet<[i32; 2]> = b
            .iter()
            .map(|p| [p.1[0].round() as i32, p.1[1].round() as i32])
            .collect();
        assert_eq!(direcoes, HashSet::from([[1, 0], [-1, 0], [0, 1], [0, -1]]));
    }

    #[test]
    fn teto_respeitado_ou_recusado_com_aviso() {
        let p = Pasta::nova("teto");
        escaneado(&[300, 300, 300])
            .save(p.0.join("Autos.pdf"))
            .unwrap();
        let antes = fs::metadata(p.0.join("Autos.pdf")).unwrap().len() as f64 / 1e6;
        let f = faz(
            &p,
            "Autos.pdf",
            None,
            &op("teto", antes + 0.1, "reduzir", 300, "original"),
        )
        .unwrap();
        assert!(f.motivo == Some("cabe") && f.caminho.is_none());
        let teto = antes / 4.0;
        let f = faz(
            &p,
            "Autos.pdf",
            None,
            &op("teto", teto, "reduzir", 300, "original"),
        )
        .unwrap();
        let tamanho = fs::metadata(f.caminho.as_ref().unwrap()).unwrap().len();
        assert_eq!((f.coube, f.depois), (Some(true), tamanho));
        assert!(tamanho as f64 <= teto * 1e6);
        // Teto impossível: entrega a menor e diz que não coube.
        escaneado(&[300; 9]).save(p.0.join("Volume.pdf")).unwrap();
        let o = op("teto", 0.1, "igualar", 300, "original");
        let f = faz(&p, "Volume.pdf", None, &o).unwrap();
        assert_eq!((f.coube, f.dpi), (Some(false), 120));
        assert!(f.caminho.is_some() && f.depois > 100_000);
        let previsto = prever(&p.0.join("Volume.pdf"), None, &p.0, &o).unwrap();
        assert_eq!(
            (previsto.coube, previsto.resolucoes),
            (Some(false), Some([300, 300]))
        );
    }

    #[test]
    fn a_previsao_fica_perto_do_resultado() {
        let p = Pasta::nova("previsao");
        let c = p.0.join("Autos.pdf");
        escaneado(&[150, 300, 300, 400, 300, 200, 300, 300])
            .save(&c)
            .unwrap();
        for o in [
            op("recomendada", 5.0, "reduzir", 300, "original"),
            op("extrema", 5.0, "igualar", 200, "pb"),
        ] {
            let previsto = prever(&c, None, &p.0.join("Temporários"), &o)
                .unwrap()
                .depois as f64;
            let feito = faz(&p, "Autos.pdf", None, &o).unwrap().depois as f64;
            assert!((previsto / feito - 1.0).abs() < 0.2, "{previsto} e {feito}");
        }
    }

    #[test]
    fn assinado_fica_byte_a_byte_e_nada_nasce() {
        let p = Pasta::nova("assinado");
        let mut b = vec![];
        escaneado(&[300]).save_to(&mut b).unwrap();
        b.extend(b"\n% /ByteRange [0 10 20 30]\n");
        fs::write(p.0.join("Contrato.pdf"), &b).unwrap();
        let o = op("extrema", 5.0, "achatar", 150, "pb");
        assert_eq!(
            faz(&p, "Contrato.pdf", None, &o).unwrap_err().codigo,
            "assinado"
        );
        assert!(
            prever(&p.0.join("Contrato.pdf"), None, &p.0, &o)
                .unwrap()
                .assinado
        );
        assert_eq!(fs::read(p.0.join("Contrato.pdf")).unwrap(), b);
        assert_eq!(
            fs::read_dir(&p.0)
                .unwrap()
                .filter(|e| e.as_ref().unwrap().path().is_file())
                .count(),
            1
        );
    }

    #[test]
    fn protegido_pede_a_senha_e_continua_protegido() {
        let p = Pasta::nova("protegido");
        let mut d = escaneado(&[300, 300]);
        let v = EncryptionVersion::V2 {
            document: &d,
            owner_password: "dono",
            user_password: "queijo",
            key_length: 128,
            permissions: Permissions::all(),
        };
        let cifra = EncryptionState::try_from(v).unwrap();
        d.encrypt(&cifra).unwrap();
        d.save(p.0.join("Laudo.pdf")).unwrap();
        let o = op("recomendada", 5.0, "reduzir", 300, "original");
        assert_eq!(faz(&p, "Laudo.pdf", None, &o).unwrap_err().codigo, "senha");
        assert_eq!(
            faz(&p, "Laudo.pdf", Some("errada"), &o).unwrap_err().codigo,
            "senha"
        );
        let c = faz(&p, "Laudo.pdf", Some("queijo"), &o)
            .unwrap()
            .caminho
            .unwrap();
        assert_eq!(
            Documento::abrir(&c, None).err().map(|e| e.codigo),
            Some("senha")
        );
        assert_eq!(olha(&c, Some("queijo")).0, [200, 200]);
    }

    #[test]
    fn cancelar_nao_deixa_nada() {
        let p = Pasta::nova("cancelar-compactar");
        let t = p.0.join("Temporários");
        escaneado(&[300, 300, 300, 300])
            .save(p.0.join("Autos.pdf"))
            .unwrap();
        let parar = AtomicBool::new(false);
        let avisar = |prontas: usize, _: usize, _: u32| parar.store(prontas > 0, Ordering::Relaxed);
        let o = op("recomendada", 5.0, "igualar", 200, "original");
        let e = fazer(&p.0.join("Autos.pdf"), None, &t, &o, &parar, &avisar).unwrap_err();
        assert_eq!(e.codigo, "cancelado");
        assert_eq!(fs::read_dir(&t).unwrap().count(), 0);
        assert!(!p.0.join("Autos (compactado).pdf").exists());
    }

    #[test]
    fn so_texto_nao_vira_imagem_e_sem_ganho_nao_ha_copia() {
        let p = Pasta::nova("nativo");
        fs::write(
            p.0.join("Tese.pdf"),
            pdf(&["Primeira", "Segunda"], "Tese", "Alguem"),
        )
        .unwrap();
        let o = op("extrema", 5.0, "reduzir", 300, "original");
        let f = faz(&p, "Tese.pdf", None, &o).unwrap();
        if let Some(c) = f.caminho {
            assert_eq!(olha(&c, None), (vec![], vec![8, 7]));
            assert!(f.depois < f.antes);
            let nome = c.file_name().unwrap().to_string_lossy().into_owned();
            // Compactar de novo a cópia não tem mais o que tirar.
            let f = faz(&p, &nome, None, &o).unwrap();
            assert!(f.motivo == Some("igual") && f.caminho.is_none());
        }
        fs::write(p.0.join("lixo.pdf"), "isto não é um PDF").unwrap();
        assert_eq!(
            faz(&p, "lixo.pdf", None, &o).unwrap_err().codigo,
            "corrompido"
        );
    }

    #[test]
    fn imagem_repetida_e_guardada_uma_vez_so() {
        let p = Pasta::nova("repetida");
        let mut d = escaneado(&[150, 150]);
        // O mesmo timbre, gravado de novo em cada uma de vinte páginas nativas.
        let (_, ultima) = d.get_pages().into_iter().next_back().unwrap();
        let timbre = foto(300, 300, 9).jpeg(90).unwrap();
        let mut nomes = Dictionary::new();
        let mut conteudo = vec![];
        for n in 0..20 {
            let ficha = dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => 300, "Height" => 300,
                "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode"
            };
            let id = d.add_object(Stream::new(ficha, timbre.clone()));
            nomes.set(format!("T{n}"), id);
            conteudo.extend(format!("q 40 0 0 40 {} 20 cm /T{n} Do Q\n", n * 5).bytes());
        }
        let conteudo = d.add_object(Stream::new(dictionary! {}, conteudo));
        let pagina = d.get_dictionary_mut(ultima).unwrap();
        pagina.set("Contents", conteudo);
        pagina.set("Resources", dictionary! { "XObject" => nomes });
        d.save(p.0.join("Oficio.pdf")).unwrap();
        let f = faz(
            &p,
            "Oficio.pdf",
            None,
            &op("leve", 5.0, "reduzir", 300, "original"),
        )
        .unwrap();
        assert!(
            f.antes > 20 * timbre.len() as u64 && f.depois + 18 * timbre.len() as u64 <= f.antes,
            "{f:?}"
        );
    }

    /// Para conferências à mão, fora dos testes de sempre:
    /// RATO_PDFS="a.pdf:b.pdf" RATO_OP='{"nivel":"recomendada",...}' cargo test --release a_mao_compactar -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_mao_compactar() {
        let op: Opcoes = serde_json::from_str(&std::env::var("RATO_OP").unwrap()).unwrap();
        let t = std::env::temp_dir().join(format!("rato-a-mao-{}", std::process::id()));
        let senha = std::env::var("RATO_SENHA").ok();
        for c in std::env::var("RATO_PDFS").unwrap().split(':') {
            let comeco = std::time::Instant::now();
            let previsto = prever(Path::new(c), senha.as_deref(), &t, &op);
            let demora = comeco.elapsed().as_secs_f32();
            println!("   previsto em {demora:.2}s: {previsto:?}");
            let comeco = std::time::Instant::now();
            let r = fazer(
                Path::new(c),
                senha.as_deref(),
                &t,
                &op,
                &AtomicBool::new(false),
                &|_, _, _| {},
            );
            let s = comeco.elapsed().as_secs_f32();
            let nome = Path::new(c)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            match r {
                Ok(f) => println!(
                    "{nome:24} {:>10} -> {:>10} {:3.0}% {s:5.2}s {:>3} dpi q{:<2} coube {:?} {} abaixo {} intocadas {}",
                    f.antes, f.depois, f.depois as f64 / f.antes as f64 * 100.0, f.dpi, f.qualidade, f.coube,
                    f.motivo.unwrap_or("feito"), f.abaixo, f.intocadas
                ),
                Err(e) => println!("{nome:24} FALHOU {}: {}", e.codigo, e.texto),
            }
            assert_eq!(fs::read_dir(&t).map_or(0, |d| d.count()), 0, "sobrou lixo");
        }
        let _ = fs::remove_dir_all(&t);
    }
}
