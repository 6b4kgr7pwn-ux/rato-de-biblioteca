//! As contas da compactação sobre os pontos de uma imagem: abrir, mudar de tamanho, tirar a cor e comprimir.

use crate::erro::{erro, Resultado};
use fax::{encoder::Encoder as Fax, Color, VecWriter};
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use std::convert::Infallible;
use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

/// Uma imagem aberta: um byte por ponto em tons de cinza, ou três em cores.
#[derive(Clone)]
pub struct Pontos {
    pub w: usize,
    pub h: usize,
    pub canais: usize,
    pub dados: Vec<u8>,
}

/// Abre os JPEG comuns. Os outros devolvem `None` e ficam para o PDFium, que abre todos, mas um de cada vez.
pub fn abrir_jpeg(b: &[u8], w: usize, h: usize) -> Option<Pontos> {
    let jeito = |cor| {
        DecoderOptions::default()
            .set_strict_mode(false)
            .set_max_width(w)
            .set_max_height(h)
            .jpeg_set_out_colorspace(cor)
    };
    let mut d = JpegDecoder::new_with_options(ZCursor::new(b), jeito(ColorSpace::RGB));
    d.decode_headers().ok()?;
    let canais = match d.input_colorspace()? {
        ColorSpace::Luma => 1,
        ColorSpace::YCbCr => 3,
        _ => return None,
    };
    if canais == 1 {
        d = JpegDecoder::new_with_options(ZCursor::new(b), jeito(ColorSpace::Luma));
    }
    let dados = d.decode().ok()?;
    (d.dimensions()? == (w, h) && dados.len() == w * h * canais).then_some(Pontos {
        w,
        h,
        canais,
        dados,
    })
}

/// Quanto cada ponto de origem pesa em cada ponto novo: o primeiro que conta e os pesos, que somam 1 << 14.
fn pesos(de: usize, para: usize) -> Vec<(usize, Vec<i32>)> {
    // Curva de Catmull-Rom, que preserva a nitidez das letras. Na redução ela se alarga e tira a média da vizinhança.
    let curva = |x: f64| {
        let x = x.abs();
        if x < 1.0 {
            (1.5 * x - 2.5) * x * x + 1.0
        } else if x < 2.0 {
            ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0
        } else {
            0.0
        }
    };
    let passo = de as f64 / para as f64;
    let largo = passo.max(1.0);
    (0..para)
        .map(|i| {
            let meio = (i as f64 + 0.5) * passo;
            let a = (meio - 2.0 * largo).floor().max(0.0) as usize;
            let b = ((meio + 2.0 * largo).ceil() as usize).min(de);
            let v: Vec<f64> = (a..b)
                .map(|j| curva((j as f64 + 0.5 - meio) / largo))
                .collect();
            let soma: f64 = v.iter().sum();
            let mut p: Vec<i32> = v
                .iter()
                .map(|x| (x / soma * 16384.0).round() as i32)
                .collect();
            // O arredondamento fica com o ponto mais pesado, para o branco continuar branco.
            let resto = 16384 - p.iter().sum::<i32>();
            if let Some(maior) = p.iter_mut().max() {
                *maior += resto;
            }
            (a, p)
        })
        .collect()
}

fn byte(v: i32) -> u8 {
    ((v + 8192) >> 14).clamp(0, 255) as u8
}

impl Pontos {
    /// Junta blocos de k x k num ponto só. Rápido, para o grosso de uma redução grande.
    pub fn juntar(self, k: usize) -> Pontos {
        let (w, h, c) = (self.w / k, self.h / k, self.canais);
        let mut dados = Vec::with_capacity(w * h * c);
        let mut soma = vec![0u32; w * c];
        let area = (k * k) as u32;
        for y in 0..h {
            soma.fill(0);
            for linha in self.dados[y * k * self.w * c..]
                .chunks_exact(self.w * c)
                .take(k)
            {
                for (x, s) in soma.iter_mut().enumerate() {
                    let x = x / c * k * c + x % c;
                    *s += (0..k).map(|i| u32::from(linha[x + i * c])).sum::<u32>();
                }
            }
            dados.extend(soma.iter().map(|s| ((s + area / 2) / area) as u8));
        }
        Pontos {
            w,
            h,
            canais: c,
            dados,
        }
    }

    pub fn ajustar(self, w: usize, h: usize) -> Pontos {
        if (self.w, self.h) == (w, h) {
            return self;
        }
        let k = (self.w / w).min(self.h / h) / 2;
        // Só quando a conta fecha: juntar blocos numa sobra deslocaria a imagem.
        if k >= 2 && self.w.is_multiple_of(k) && self.h.is_multiple_of(k) {
            return self.juntar(k).ajustar(w, h);
        }
        let c = self.canais;
        let mut meio = Vec::with_capacity(self.w * h * c);
        let mut soma = vec![0i32; self.w * c];
        for (a, p) in pesos(self.h, h) {
            soma.fill(0);
            for (linha, p) in self.dados[a * self.w * c..]
                .chunks_exact(self.w * c)
                .zip(&p)
            {
                for (s, v) in soma.iter_mut().zip(linha) {
                    *s += p * i32::from(*v);
                }
            }
            meio.extend(soma.iter().map(|&s| byte(s)));
        }
        let lados = pesos(self.w, w);
        let mut dados = Vec::with_capacity(w * h * c);
        for linha in meio.chunks_exact(self.w * c) {
            for (a, p) in &lados {
                if c == 1 {
                    let s = linha[*a..].iter().zip(p).map(|(v, p)| p * i32::from(*v));
                    dados.push(byte(s.sum()));
                } else {
                    let mut s = [0i32; 3];
                    for (v, p) in linha[a * 3..].as_chunks::<3>().0.iter().zip(p) {
                        for i in 0..3 {
                            s[i] += p * i32::from(v[i]);
                        }
                    }
                    dados.extend(s.map(byte));
                }
            }
        }
        Pontos {
            w,
            h,
            canais: c,
            dados,
        }
    }

    /// Foi escaneada em cores, mas só tem preto, branco e cinza?
    /// Olha a média de cada quadradinho, para que a franja colorida que o scanner deixa nas letras não conte.
    pub fn sem_cor(&self) -> bool {
        const LADO: usize = 8;
        if self.canais == 1 {
            return true;
        }
        let largura = self.w.div_ceil(LADO);
        let mut achados = 0;
        for faixa in self.dados.chunks(self.w * 3 * LADO) {
            let mut quadros = vec![[0i32; 3]; largura];
            for linha in faixa.chunks_exact(self.w * 3) {
                for (q, pontos) in quadros.iter_mut().zip(linha.chunks(3 * LADO)) {
                    for p in pontos.as_chunks::<3>().0 {
                        let [r, g, b] = p.map(i32::from);
                        q[0] += r - g;
                        q[1] += b - g;
                        q[2] += 1;
                    }
                }
            }
            achados += quadros
                .iter()
                .filter(|[r, b, n]| r.abs().max(b.abs()).max((r - b).abs()) > 7 * n)
                .count();
            if achados > 1 {
                return false;
            }
        }
        true
    }

    pub fn cinza(self) -> Pontos {
        if self.canais == 1 {
            return self;
        }
        let dados = self.dados.as_chunks::<3>().0.iter().map(|p| {
            let [r, g, b] = p.map(u32::from);
            ((r * 19595 + g * 38470 + b * 7471 + 32768) >> 16) as u8
        });
        Pontos {
            dados: dados.collect(),
            canais: 1,
            ..self
        }
    }

    /// Onde separar o preto do branco: 160 em papel branco, como na referência, e menos em papel escuro ou amarelado.
    pub fn corte(&self) -> u8 {
        let mut conta = [0u32; 256];
        self.dados.iter().for_each(|&v| conta[usize::from(v)] += 1);
        let perto = |i: usize| {
            conta[i.saturating_sub(4)..(i + 5).min(256)]
                .iter()
                .sum::<u32>()
        };
        let papel = (128..256).max_by_key(|&i| perto(i)).unwrap_or(255);
        // Página quase sem claro é uma foto, e não papel.
        let claro = conta[128..].iter().sum::<u32>() as usize * 5 > self.dados.len();
        (160 * if claro { papel } else { 255 } / 255).max(90) as u8
    }

    pub fn jpeg(&self, qualidade: u8) -> Resultado<Vec<u8>> {
        let mut b = vec![];
        let mut e = Encoder::new(&mut b, qualidade);
        e.set_sampling_factor(SamplingFactor::F_2_2);
        e.set_optimized_huffman_tables(true);
        let (w, h) = (self.w as u16, self.h as u16);
        let cor = if self.canais == 1 {
            ColorType::Luma
        } else {
            ColorType::Rgb
        };
        match e.encode(&self.dados, w, h, cor) {
            Ok(()) => Ok(b),
            Err(e) => erro("outro", format!("Não consegui comprimir uma imagem: {e}")),
        }
    }

    /// Preto e branco, pelo método do fax (CCITT G4), que não perde nada. Só para tons de cinza.
    pub fn g4(&self, corte: u8) -> Vec<u8> {
        let mut f = Fax::new(VecWriter::with_capacity(self.dados.len() / 16));
        for linha in self.dados.chunks_exact(self.w) {
            let cores = linha.iter().map(|&v| match v >= corte {
                true => Color::White,
                false => Color::Black,
            });
            let Ok(()): Result<(), Infallible> = f.encode_line(cores, self.w as u32);
        }
        let Ok(v): Result<VecWriter, Infallible> = f.finish();
        v.finish()
    }

    /// Sem perda nenhuma, para máscaras de transparência: cada linha guarda só a diferença para a de cima.
    pub fn exato(&self) -> Vec<u8> {
        let passo = self.w * self.canais;
        let mut b = Vec::with_capacity(self.dados.len() + self.h);
        let mut antes = &vec![0u8; passo][..];
        for linha in self.dados.chunks_exact(passo) {
            b.push(2);
            b.extend(linha.iter().zip(antes).map(|(a, b)| a.wrapping_sub(*b)));
            antes = linha;
        }
        crate::pdf::comprimir(&b)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pagina(w: usize, h: usize, canais: usize, cor: impl Fn(usize, usize) -> [u8; 3]) -> Pontos {
        let dados = (0..w * h).flat_map(|i| cor(i % w, i / w)[..canais].to_vec());
        Pontos {
            w,
            h,
            canais,
            dados: dados.collect(),
        }
    }

    #[test]
    fn muda_de_tamanho_sem_deslocar_nem_escurecer() {
        for (w, h) in [(40, 30), (13, 11), (130, 90), (10, 8)] {
            let p = pagina(
                80,
                60,
                3,
                |x, _| if x < 40 { [0, 90, 200] } else { [255; 3] },
            );
            let n = p.ajustar(w, h);
            assert_eq!((n.w, n.h, n.dados.len()), (w, h, w * h * 3));
            let ponto = |x: usize, y: usize| &n.dados[(y * w + x) * 3..][..3];
            assert_eq!(ponto(0, 0), [0, 90, 200], "{w} x {h}");
            assert_eq!(ponto(w - 1, h - 1), [255; 3], "{w} x {h}");
        }
    }

    #[test]
    fn percebe_a_cor_pequena_e_ignora_a_franja_do_scanner() {
        let franja = |x: usize, _| match x % 16 {
            0 => [90, 60, 60],
            1 => [60, 60, 90],
            _ => [250, 250, 248],
        };
        assert!(pagina(160, 160, 3, franja).sem_cor());
        // Uma rubrica azul de 24 x 24 pontos numa página cinza.
        let rubrica = |x: usize, y: usize| match (x, y) {
            (40..64, 40..64) => [40, 40, 160],
            _ => franja(x, y),
        };
        assert!(!pagina(160, 160, 3, rubrica).sem_cor());
    }

    #[test]
    fn jpeg_vai_e_volta() {
        for canais in [1, 3] {
            let p = pagina(64, 48, canais, |x, _| [x as u8 * 3, 128, 200]);
            let b = p.jpeg(90).unwrap();
            let v = abrir_jpeg(&b, 64, 48).unwrap();
            assert_eq!(v.canais, canais);
            let longe = p.dados.iter().zip(&v.dados).map(|(a, b)| a.abs_diff(*b));
            assert!(longe.max().unwrap() < 24);
            assert!(
                abrir_jpeg(&b, 63, 48).is_none(),
                "medida diferente da ficha"
            );
        }
    }

    #[test]
    fn corte_acompanha_o_papel() {
        let folha = |papel: u8| pagina(50, 50, 1, move |x, _| [if x < 5 { 30 } else { papel }; 3]);
        assert_eq!(folha(255).corte(), 160);
        let velho = folha(150).corte();
        assert!((90..110).contains(&velho), "{velho}");
    }
}
