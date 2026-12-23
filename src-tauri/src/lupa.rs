//! A lupa: um segundo leitor, para páginas difíceis (foto de documento, papel manchado, letra apagada).
//! Dois modelos pequenos, que rodam só neste computador: um acha as linhas da página, o outro lê cada uma.
//! Conhece as letras latinas com todos os acentos. Não lê grego nem o "ſ" longo dos impressos antigos.

use crate::arquivos::tranca;
use crate::erro::{erro, Resultado};
use crate::leitor::{para_procurar, pasta_do_pacote, Figura, Palavra};
use rten::{Model, RunOptions, ThreadPool};
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Lado maior da página, em pontos, na hora de achar as linhas. Mais do que isto gasta memória e não acha mais.
const LADO: f32 = 1600.0;
/// Altura em que cada linha é lida, fixa no modelo.
const ALTO: usize = 48;
/// Largura máxima de uma linha: umas dez vezes a de um livro.
const LARGO: f32 = 6000.0;
/// Os sinais que o modelo conhece, um por linha, na ordem dele. O espaço vem depois do último.
const LETRAS: &str = include_str!("letras.txt");

/// Tons de cinza como o modelo que acha linhas espera: média e desvio de cada cor.
const PARA_ACHAR: [(f32, f32); 3] = [(0.485, 0.229), (0.456, 0.224), (0.406, 0.225)];
const PARA_LER: [(f32, f32); 3] = [(0.5, 0.5); 3];

struct Modelos {
    achar: Model,
    ler: Model,
}

/// Uma para a tarefa inteira. Atende uma página por vez, com todos os núcleos, para a memória não crescer.
pub struct Lupa {
    modelos: Mutex<Option<Modelos>>,
    /// Todos juntos, para achar as linhas.
    juntos: Arc<ThreadPool>,
    /// Um a um, para ler várias linhas ao mesmo tempo.
    cada: Vec<Arc<ThreadPool>>,
}

/// Uma linha de texto na página: centro, tamanho e quanto desce a cada ponto andado para a direita.
struct Linha {
    x: f32,
    y: f32,
    largo: f32,
    alto: f32,
    desce: f32,
    /// Margem que se somou em volta das letras.
    margem: f32,
}

impl Lupa {
    pub fn nova(nucleos: usize) -> Self {
        Lupa {
            modelos: Mutex::new(None),
            juntos: Arc::new(ThreadPool::with_num_threads(nucleos)),
            cada: (0..nucleos)
                .map(|_| Arc::new(ThreadPool::with_num_threads(1)))
                .collect(),
        }
    }

    /// Só ajuda quando todos os idiomas pedidos usam letras que ela conhece.
    pub fn serve(idiomas: &[String]) -> bool {
        idiomas
            .iter()
            .all(|i| !matches!(i.as_str(), "grc" | "ell" | "frm"))
    }

    /// Palavras da página, que já deve estar em pé.
    pub fn ler(&self, f: &Figura, parar: &AtomicBool) -> Resultado<Vec<Palavra>> {
        let mut guarda = tranca(&self.modelos);
        let parou = || parar.load(Ordering::Relaxed);
        if parou() {
            return erro("cancelado", "Cancelado.");
        }
        let m = match &mut *guarda {
            Some(m) => m,
            vazio => vazio.insert(abrir()?),
        };
        let letras: Vec<&str> = LETRAS.lines().chain([" "]).collect();
        let linhas = self.linhas(&m.achar, f)?;
        let proxima = AtomicUsize::new(0);
        let lidas = Mutex::new(vec![vec![]; linhas.len()]);
        let trabalho = |nucleo: &Arc<ThreadPool>| -> Resultado<()> {
            while !parou() {
                let i = proxima.fetch_add(1, Ordering::Relaxed);
                let Some(l) = linhas.get(i) else { break };
                let p = palavras(&m.ler, nucleo, f, l, &letras)?;
                tranca(&lidas)[i] = p;
            }
            Ok(())
        };
        std::thread::scope(|s| {
            let todos: Vec<_> = self.cada.iter().map(|n| s.spawn(|| trabalho(n))).collect();
            todos.into_iter().try_for_each(|t| {
                t.join()
                    .unwrap_or_else(|_| erro("leitor", "O leitor de páginas difíceis falhou."))
            })
        })?;
        if parou() {
            return erro("cancelado", "Cancelado.");
        }
        let lidas = std::mem::take(&mut *tranca(&lidas));
        Ok(lidas.into_iter().flatten().collect())
    }

    fn linhas(&self, m: &Model, f: &Figura) -> Resultado<Vec<Linha>> {
        let e = (LADO / f.w.max(f.h) as f32).min(1.0);
        // O modelo só aceita lados múltiplos de 32.
        let lado = |v: usize| ((v as f32 * e / 32.0).round() as usize).max(1) * 32;
        let (w, h) = (lado(f.w), lado(f.h));
        let mapa = rodar::<4>(
            m,
            &self.juntos,
            tres_cores(&reduzir(f, w, h), w, h, &PARA_ACHAR),
        )?;
        let mapa = mapa.to_vec();
        if mapa.len() != w * h {
            return erro("leitor", "O leitor de páginas difíceis falhou.");
        }
        let (kx, ky) = (f.w as f32 / w as f32, f.h as f32 / h as f32);
        Ok(manchas(&mapa, w)
            .iter()
            .filter_map(|m| linha(m, &mapa, w))
            .map(|l| Linha {
                x: l.x * kx,
                y: l.y * ky,
                largo: l.largo * kx,
                alto: l.alto * ky,
                desce: l.desce * ky / kx,
                margem: l.margem * kx,
            })
            .collect())
    }
}

/// Uma passada pelo modelo.
fn rodar<const N: usize>(
    m: &Model,
    nucleos: &Arc<ThreadPool>,
    dados: NdTensor<f32, 4>,
) -> Resultado<NdTensor<f32, N>> {
    let op = RunOptions::default().with_thread_pool(Some(nucleos.clone()));
    let r = m.run_one(dados.view().into(), Some(op));
    match r.map(NdTensor::<f32, N>::try_from) {
        Ok(Ok(t)) => Ok(t),
        _ => erro("leitor", "O leitor de páginas difíceis falhou."),
    }
}

/// As palavras de uma linha, da esquerda para a direita.
fn palavras(
    m: &Model,
    nucleo: &Arc<ThreadPool>,
    f: &Figura,
    l: &Linha,
    letras: &[&str],
) -> Resultado<Vec<Palavra>> {
    let mut saida = vec![];
    let k = l.alto / ALTO as f32;
    let w = (l.largo / k).ceil().clamp(16.0, LARGO) as usize;
    let r = rodar::<3>(
        m,
        nucleo,
        tres_cores(&recortar(f, l, w), w, ALTO, &PARA_LER),
    )?;
    let (passos, sinais) = (r.size(1), r.size(2));
    let r = r.to_vec();
    // Em cada passo, da esquerda para a direita, o sinal mais provável. Zero é "nada", e repetido conta uma vez.
    let mut lidos: Vec<(usize, f32, &str)> = vec![];
    let mut antes = 0;
    for (passo, p) in r.chunks(sinais).enumerate() {
        let (s, certeza) = p
            .iter()
            .enumerate()
            .fold((0, 0.0), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
        if s != 0 && s != antes {
            if let Some(t) = letras.get(s - 1) {
                lidos.push((passo, certeza, t));
            }
        }
        antes = s;
    }
    let onde = |passo: f32| (passo + 0.5) / passos as f32 * l.largo;
    let (inicio, fim) = (l.margem * 0.8, l.largo - l.margem * 0.8);
    let vazio = |i: usize| lidos[i].2 == " ";
    let mut i = 0;
    while i < lidos.len() {
        if vazio(i) {
            i += 1;
            continue;
        }
        let ate = (i..lidos.len()).find(|&j| vazio(j)).unwrap_or(lidos.len());
        // A palavra vai de um espaço ao outro, com uma folga.
        let folga = l.alto * 0.1;
        let x0 = if i == 0 {
            inicio
        } else {
            (onde(lidos[i - 1].0 as f32) + folga).min(onde(lidos[i].0 as f32))
        };
        let x1 = if ate == lidos.len() {
            fim
        } else {
            (onde(lidos[ate].0 as f32) - folga).max(onde(lidos[ate - 1].0 as f32))
        };
        let texto: String = lidos[i..ate].iter().map(|c| c.2).collect();
        let certeza = lidos[i..ate].iter().map(|c| c.1).sum::<f32>() / (ate - i) as f32;
        // As letras ocupam o miolo da faixa; a linha de base fica um pouco abaixo do centro.
        let ponto = |x: f32| {
            let dx = x - l.largo / 2.0;
            [l.x + dx, l.y + l.alto * 0.22 + dx * l.desce]
        };
        if x1 - x0 >= 1.0 {
            saida.push(Palavra {
                texto: para_procurar(&texto),
                fim_da_linha: ate == lidos.len(),
                de: ponto(x0),
                ate: ponto(x1),
                alto: (l.alto * 0.55).max(4.0),
                certeza: regua(certeza),
            });
        }
        i = ate;
    }
    Ok(saida)
}

fn abrir() -> Resultado<Modelos> {
    let pasta = pasta_do_pacote("lupa", "lupa/modelos");
    let abre = |nome: &str| {
        Model::load_file(pasta.join(nome)).or_else(|e| {
            eprintln!("A lupa não abriu {nome} em {}: {e}", pasta.display());
            erro(
                "leitor",
                "O app está incompleto: falta o leitor de páginas difíceis. Instale-o de novo.",
            )
        })
    };
    Ok(Modelos {
        achar: abre("achar.onnx")?,
        ler: abre("ler.onnx")?,
    })
}

/// Reduz a página: cada ponto é a média dos que ele cobre.
fn reduzir(f: &Figura, w: usize, h: usize) -> Vec<f32> {
    let faixa = |i: usize, de: usize, para: usize| {
        let a = (i * de / para).min(de - 1);
        a..((i + 1) * de).div_ceil(para).clamp(a + 1, de)
    };
    let mut saida = Vec::with_capacity(w * h);
    for y in 0..h {
        let ys = faixa(y, f.h, h);
        for x in 0..w {
            let xs = faixa(x, f.w, w);
            let n = xs.len() * ys.len();
            let soma: u32 = ys
                .clone()
                .flat_map(|l| &f.cinza[l * f.w + xs.start..l * f.w + xs.end])
                .map(|&v| v as u32)
                .sum();
            saida.push(soma as f32 / n as f32);
        }
    }
    saida
}

/// Os modelos esperam três cores. A página cinza entra igual nas três.
fn tres_cores(v: &[f32], w: usize, h: usize, medidas: &[(f32, f32); 3]) -> NdTensor<f32, 4> {
    let dados = medidas
        .iter()
        .flat_map(|(media, desvio)| v.iter().map(move |x| (x / 255.0 - media) / desvio))
        .collect::<Vec<f32>>();
    NdTensor::from_data([1, 3, h, w], dados)
}

/// Junta os pontos vizinhos em que o modelo viu texto.
fn manchas(mapa: &[f32], w: usize) -> Vec<Vec<usize>> {
    let h = mapa.len() / w;
    let mut visto: Vec<bool> = mapa.iter().map(|&p| p <= 0.3).collect();
    let (mut todas, mut pilha) = (vec![], vec![]);
    for i in 0..mapa.len() {
        if visto[i] {
            continue;
        }
        visto[i] = true;
        pilha.push(i);
        let mut m = vec![];
        while let Some(j) = pilha.pop() {
            m.push(j);
            let (x, y) = (j % w, j / w);
            let vizinhos = [
                (x > 0).then(|| j - 1),
                (x + 1 < w).then(|| j + 1),
                (y > 0).then(|| j - w),
                (y + 1 < h).then(|| j + w),
            ];
            for k in vizinhos.into_iter().flatten() {
                if !visto[k] {
                    visto[k] = true;
                    pilha.push(k);
                }
            }
        }
        todas.push(m);
    }
    todas
}

/// A lupa é otimista: abaixo de 0,8 quase sempre errou. Aqui a certeza passa para a régua do outro leitor, de 0 a 100,
/// em que 60 é o mínimo aceito.
fn regua(certeza: f32) -> f32 {
    (100.0 - (1.0 - certeza) * 180.0).max(0.0)
}

/// Da mancha à linha de texto, com a inclinação própria dela: foto de documento quase nunca é bem reta.
fn linha(m: &[usize], mapa: &[f32], w: usize) -> Option<Linha> {
    let n = m.len() as f32;
    if n < 12.0 || m.iter().map(|&j| mapa[j]).sum::<f32>() / n < 0.5 {
        return None;
    }
    let ponto = |j: usize| ((j % w) as f32, (j / w) as f32);
    let (mut mx, mut my) = (0.0, 0.0);
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for (x, y) in m.iter().map(|&j| ponto(j)) {
        (mx, my) = (mx + x / n, my + y / n);
        (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
    }
    let (largo, alto) = (x1 - x0 + 1.0, y1 - y0 + 1.0);
    if alto > largo * 1.5 && alto > 24.0 {
        return None; // texto de lado, que ela não lê
    }
    let mut desce = 0.0;
    if largo > 4.0 * alto {
        let (mut xx, mut xy) = (0.0, 0.0);
        for (x, y) in m.iter().map(|&j| ponto(j)) {
            xx += (x - mx) * (x - mx);
            xy += (x - mx) * (y - my);
        }
        desce = (xy / xx).clamp(-0.12, 0.12);
    }
    let (mut t, mut b) = (f32::MAX, f32::MIN);
    for (x, y) in m.iter().map(|&j| ponto(j)) {
        let d = y - my - desce * (x - mx);
        (t, b) = (t.min(d), b.max(d));
    }
    // O modelo marca só o miolo das letras. A margem devolve o que falta.
    let alto = b - t + 1.0;
    let margem = largo * alto * 1.6 / (2.0 * (largo + alto));
    let x = (x0 + x1) / 2.0;
    Some(Linha {
        x,
        y: my + desce * (x - mx) + (t + b) / 2.0,
        largo: largo + 2.0 * margem,
        alto: alto + 2.0 * margem,
        desce,
        margem,
    })
}

/// A linha, endireitada, com a altura que o modelo lê.
fn recortar(f: &Figura, l: &Linha, w: usize) -> Vec<f32> {
    let (kx, ky) = (l.largo / w as f32, l.alto / ALTO as f32);
    let ponto = |x: f32, y: f32| {
        let (x, y) = (
            x.clamp(0.0, (f.w - 1) as f32),
            y.clamp(0.0, (f.h - 1) as f32),
        );
        let (a, b) = (
            (x as usize).min(f.w.max(2) - 2),
            (y as usize).min(f.h.max(2) - 2),
        );
        let (fx, fy) = (x - a as f32, y - b as f32);
        let v = |i: usize, j: usize| f.cinza[(b + j) * f.w + a + i] as f32;
        (v(0, 0) * (1.0 - fx) + v(1, 0) * fx) * (1.0 - fy)
            + (v(0, 1) * (1.0 - fx) + v(1, 1) * fx) * fy
    };
    let mut saida = Vec::with_capacity(w * ALTO);
    for y in 0..ALTO {
        for x in 0..w {
            // Quatro amostras por ponto, para a letra miúda não falhar.
            let soma: f32 = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
                .iter()
                .map(|(i, j)| {
                    let dx = (x as f32 + i) * kx - l.largo / 2.0;
                    let dy = (y as f32 + j) * ky - l.alto / 2.0;
                    ponto(l.x + dx, l.y + dy + dx * l.desce)
                })
                .sum();
            saida.push(soma / 4.0);
        }
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_entra_com_letras_que_conhece() {
        let l = |v: &[&str]| v.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        assert!(Lupa::serve(&l(&["por", "fra", "lat", "deu"])));
        assert!(!Lupa::serve(&l(&["por", "grc"])));
        assert!(!Lupa::serve(&l(&["frm", "fra"])));
        let todas: String = LETRAS.lines().collect();
        for c in "áàâãéêíóôõúüçñäößèìòùëïîûœæÁÇÉÕ§ºª«»“”€".chars()
        {
            assert!(todas.contains(c), "falta {c}");
        }
    }

    #[test]
    fn duvida_da_lupa_fica_abaixo_do_minimo() {
        assert!(regua(0.77) < 60.0 && regua(0.79) > 60.0);
        assert_eq!((regua(1.0), regua(0.1)), (100.0, 0.0));
    }

    #[test]
    fn mancha_torta_vira_linha_inclinada() {
        let (w, h) = (320, 96);
        let mut mapa = vec![0.0; w * h];
        for x in 40..280 {
            let y = 30 + x / 20;
            (y..y + 8).for_each(|y| mapa[y * w + x] = 0.9);
        }
        mapa[5 * w + 5] = 0.9; // cisco
        let m = manchas(&mapa, w);
        let l: Vec<Linha> = m.iter().filter_map(|m| linha(m, &mapa, w)).collect();
        assert_eq!((m.len(), l.len()), (2, 1));
        assert!((l[0].desce - 0.05).abs() < 0.005, "{}", l[0].desce);
        assert!((l[0].x - 159.5).abs() < 1.0 && (l[0].y - 41.5).abs() < 1.5);
        assert!(l[0].alto < 24.0, "{}", l[0].alto);
    }

    #[test]
    fn parada_vale_antes_de_comecar() {
        let f = Figura {
            w: 64,
            h: 64,
            dpi: 300,
            cinza: vec![255; 4096],
        };
        let l = Lupa::nova(2);
        assert_eq!(
            l.ler(&f, &AtomicBool::new(true)).unwrap_err().codigo,
            "cancelado"
        );
        assert!(l.ler(&f, &AtomicBool::new(false)).unwrap().is_empty());
    }
}
