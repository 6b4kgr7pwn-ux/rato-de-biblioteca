//! Página difícil (foto de documento, fundo estampado, letra apagada): o leitor passa várias vezes, com preparos
//! diferentes da imagem, e aqui se fica, em cada lugar da página, com a palavra lida com mais segurança.

use crate::leitor::Palavra;

/// Abaixo desta certeza, de 0 a 100, a palavra é mais provavelmente mancha do que letra.
const CERTEZA: f32 = 60.0;

/// Acima de tantas linhas (planta, tabela enorme), comparar todas com todas demora.
const MUITAS: usize = 400;

struct Achada {
    passada: usize,
    p: Palavra,
    /// Caixa em pé que envolve a palavra: esquerda, topo, direita e base.
    caixa: [f32; 4],
    /// Lugar na ordem de leitura da primeira passada, quando ela viu algo ali.
    ordem: Option<usize>,
}

fn direcao(p: &Palavra) -> [f32; 2] {
    let (x, y) = (p.ate[0] - p.de[0], p.ate[1] - p.de[1]);
    let t = x.hypot(y).max(1.0);
    [x / t, y / t]
}

fn caixa(p: &Palavra) -> [f32; 4] {
    let d = direcao(p);
    // Das letras para cima, na direção da leitura.
    let (cx, cy) = (d[1] * p.alto, -d[0] * p.alto);
    let (x, y) = (
        [p.de[0], p.ate[0], p.de[0] + cx, p.ate[0] + cx],
        [p.de[1], p.ate[1], p.de[1] + cy, p.ate[1] + cy],
    );
    let menor = |v: [f32; 4]| v.into_iter().fold(f32::MAX, f32::min);
    let maior = |v: [f32; 4]| v.into_iter().fold(f32::MIN, f32::max);
    [menor(x), menor(y), maior(x), maior(y)]
}

fn no_mesmo_lugar(a: &[f32; 4], b: &[f32; 4]) -> bool {
    let (l, h) = (
        a[2].min(b[2]) - a[0].max(b[0]),
        a[3].min(b[3]) - a[1].max(b[1]),
    );
    let area = |c: &[f32; 4]| (c[2] - c[0]) * (c[3] - c[1]);
    l > 0.0 && h > 0.0 && l * h > 0.25 * area(a).min(area(b))
}

/// A palavra vale? Pedaço de uma ou duas letras costuma ser sujeira, e por isso precisa de mais certeza.
fn vale(p: &Palavra) -> bool {
    let letras = p.texto.chars().filter(|c| c.is_alphanumeric()).count();
    letras > 0 && p.certeza >= if letras < 3 { CERTEZA + 15.0 } else { CERTEZA }
}

/// A mesma palavra em duas passadas? O ponto ou a vírgula do fim não contam.
fn iguais(a: &str, b: &str) -> bool {
    let limpa = |t: &str| t.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    let a = limpa(a);
    !a.is_empty() && a == limpa(b)
}

/// Junta as passadas. A primeira dá a ordem de leitura. `acordo` é quanto sobe a certeza de uma palavra a cada outra
/// passada que leu o mesmo naquele lugar; zero, quando as passadas são do mesmo leitor e erram juntas.
pub fn fundir(passadas: Vec<Vec<Palavra>>, acordo: f32) -> Vec<Palavra> {
    let mut todas: Vec<Achada> = passadas
        .into_iter()
        .enumerate()
        .flat_map(|(n, v)| {
            v.into_iter().enumerate().map(move |(i, p)| Achada {
                passada: n,
                caixa: caixa(&p),
                ordem: (n == 0).then_some(i),
                p,
            })
        })
        .collect();
    if acordo > 0.0 {
        let votos: Vec<f32> = todas.iter().map(|a| votos(a, &todas)).collect();
        for (a, v) in todas.iter_mut().zip(votos) {
            a.p.certeza += v * acordo;
        }
    }
    // Na dúvida entre duas leituras do mesmo lugar, a mais longa costuma ser a palavra inteira.
    let peso = |a: &Achada| {
        a.p.certeza + 1.5 * a.p.texto.chars().count().min(8) as f32
            - if vale(&a.p) { 0.0 } else { 200.0 }
    };
    todas.sort_by(|a, b| peso(b).total_cmp(&peso(a)));
    let mut ficam: Vec<Achada> = vec![];
    for a in todas {
        match ficam
            .iter_mut()
            .find(|f| no_mesmo_lugar(&f.caixa, &a.caixa))
        {
            Some(f) => f.ordem = [f.ordem, a.ordem].into_iter().flatten().min(),
            None if vale(&a.p) => ficam.push(a),
            None => {}
        }
    }
    em_linhas(ficam)
}

/// Quantas outras passadas leram o mesmo no mesmo lugar.
fn votos(a: &Achada, todas: &[Achada]) -> f32 {
    let mut quem: Vec<usize> = todas
        .iter()
        .filter(|b| b.passada != a.passada && no_mesmo_lugar(&a.caixa, &b.caixa))
        .filter(|b| iguais(&a.p.texto, &b.p.texto))
        .map(|b| b.passada)
        .collect();
    quem.sort_unstable();
    quem.dedup();
    quem.len() as f32
}

/// Refaz as linhas: palavras seguidas, na mesma direção e na mesma altura.
fn em_linhas(mut soltas: Vec<Achada>) -> Vec<Palavra> {
    let ao_longo = |a: &Achada, d: [f32; 2]| a.p.de[0] * d[0] + a.p.de[1] * d[1];
    let fim = |a: &Achada, d: [f32; 2]| a.p.ate[0] * d[0] + a.p.ate[1] * d[1];
    let atraves = |a: &Achada, d: [f32; 2]| a.p.de[1] * d[0] - a.p.de[0] * d[1];
    soltas.sort_by(|a, b| ao_longo(a, direcao(&a.p)).total_cmp(&ao_longo(b, direcao(&b.p))));
    let mut linhas: Vec<Vec<Achada>> = vec![];
    for a in soltas {
        let (d, h) = (direcao(&a.p), a.p.alto);
        let cabe = |l: &Vec<Achada>| {
            let u = &l[l.len() - 1];
            let (e, g) = (direcao(&u.p), u.p.alto);
            let vao = ao_longo(&a, e) - fim(u, e);
            d[0] * e[0] + d[1] * e[1] > 0.98
                && (atraves(&a, e) - atraves(u, e)).abs() < 0.45 * h.min(g)
                && (0.5..2.0).contains(&(h / g))
                && vao < 2.0 * h.max(g)
                && vao > -h.max(g)
        };
        match linhas.iter_mut().find(|l| cabe(l)) {
            Some(l) => l.push(a),
            None => linhas.push(vec![a]),
        }
    }
    // Linha que a primeira passada não viu entra logo depois da que está acima dela.
    let caixas: Vec<([f32; 4], Option<usize>)> = linhas
        .iter()
        .map(|l| {
            let c = l
                .iter()
                .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |c, a| {
                    let k = a.caixa;
                    [
                        c[0].min(k[0]),
                        c[1].min(k[1]),
                        c[2].max(k[2]),
                        c[3].max(k[3]),
                    ]
                });
            (c, l.iter().filter_map(|a| a.ordem).min())
        })
        .collect();
    let vistas = caixas.iter().filter(|c| c.1.is_some()).count();
    // Se a primeira passada viu pouco, a ordem dela não serve de guia.
    let fila = if vistas * 3 < caixas.len() * 2 && caixas.len() <= MUITAS {
        ordem_na_pagina(&caixas.iter().map(|c| c.0).collect::<Vec<_>>())
    } else {
        ordem_da_primeira(&caixas)
    };
    let mut linhas: Vec<_> = linhas.into_iter().map(Some).collect();
    let mut saida = vec![];
    for i in fila {
        let mut l: Vec<Palavra> = linhas[i]
            .take()
            .into_iter()
            .flatten()
            .map(|a| a.p)
            .collect();
        alinhar(&mut l);
        saida.append(&mut l);
    }
    saida
}

/// Na ordem da primeira passada, com cada linha que ela não viu logo depois da que está acima.
fn ordem_da_primeira(caixas: &[([f32; 4], Option<usize>)]) -> Vec<usize> {
    let chave = |i: usize| {
        let (c, ordem) = caixas[i];
        if let Some(o) = ordem {
            return (o as f32, 0.0, c[0]);
        }
        let acima = caixas
            .iter()
            .filter(|(k, o)| o.is_some() && k[1] < c[1] && k[0] < c[2] && c[0] < k[2])
            .max_by(|a, b| a.0[1].total_cmp(&b.0[1]));
        let depois = acima.and_then(|a| a.1).map_or(-0.5, |o| o as f32 + 0.5);
        (depois, c[1], c[0])
    };
    let mut fila: Vec<_> = (0..caixas.len()).map(|i| (chave(i), i)).collect();
    fila.sort_by(|(a, _), (b, _)| {
        a.0.total_cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
    });
    fila.into_iter().map(|(_, i)| i).collect()
}

/// Pela posição, coluna por coluna. Uma linha vem antes da que está abaixo dela, e a coluna da esquerda vem antes da
/// que está à direita, a menos que entre as duas haja uma linha que atravesse ambas, como um título.
fn ordem_na_pagina(c: &[[f32; 4]]) -> Vec<usize> {
    let meio = |i: usize| (c[i][1] + c[i][3]) / 2.0;
    let folga = |i: usize, j: usize| 0.3 * (c[i][3] - c[i][1]).min(c[j][3] - c[j][1]);
    let juntas = |i: usize, j: usize| c[i][0].max(c[j][0]) + folga(i, j) < c[i][2].min(c[j][2]);
    let antes = |i: usize, j: usize| {
        if juntas(i, j) {
            return meio(i) < meio(j);
        }
        let (alto, baixo) = (meio(i).min(meio(j)), meio(i).max(meio(j)));
        c[i][0] < c[j][0]
            && !(0..c.len())
                .any(|k| meio(k) > alto && meio(k) < baixo && juntas(k, i) && juntas(k, j))
    };
    let n = c.len();
    let mut de_cima: Vec<usize> = (0..n).collect();
    de_cima.sort_by(|&a, &b| {
        meio(a)
            .total_cmp(&meio(b))
            .then(c[a][0].total_cmp(&c[b][0]))
    });
    // Quem vem antes de cada linha. Sai primeiro quem não espera ninguém; num impasse, a mais alta.
    let mut espera: Vec<usize> = (0..n)
        .map(|j| (0..n).filter(|&i| i != j && antes(i, j)).count())
        .collect();
    let (mut fila, mut saiu) = (Vec::with_capacity(n), vec![false; n]);
    while fila.len() < n {
        let livres = || de_cima.iter().copied().filter(|&i| !saiu[i]);
        let i = livres().find(|&i| espera[i] == 0).or(livres().next());
        let Some(i) = i else { break };
        saiu[i] = true;
        fila.push(i);
        for j in (0..n).filter(|&j| !saiu[j] && antes(i, j)) {
            espera[j] -= 1;
        }
    }
    fila
}

/// Cada passada tem a sua linha de base. Aqui todas as palavras da linha passam a se apoiar na mesma.
fn alinhar(l: &mut [Palavra]) {
    let (a, b) = (l[0].de, l[l.len() - 1].ate);
    let t = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.0);
    let d = [(b[0] - a[0]) / t, (b[1] - a[1]) / t];
    for p in l.iter_mut() {
        p.fim_da_linha = false;
        for q in [&mut p.de, &mut p.ate] {
            let k = (q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1];
            *q = [a[0] + k * d[0], a[1] + k * d[1]];
        }
    }
    mesma_altura(l);
    l[l.len() - 1].fim_da_linha = true;
}

/// Na mesma linha, todas com a mesma altura: a maior que não seja um traço ou mancha.
pub fn mesma_altura(l: &mut [Palavra]) {
    let mut a: Vec<f32> = l.iter().map(|p| p.alto).collect();
    a.sort_by(f32::total_cmp);
    let teto = a[a.len() / 2] * 1.5;
    let alto = a
        .iter()
        .rev()
        .find(|&&v| v <= teto)
        .copied()
        .unwrap_or(teto);
    l.iter_mut().for_each(|p| p.alto = alto);
}

#[cfg(test)]
mod testes {
    use super::*;

    fn p(texto: &str, x: f32, y: f32, certeza: f32) -> Palavra {
        Palavra {
            texto: texto.into(),
            fim_da_linha: false,
            de: [x, y],
            ate: [x + 20.0 * texto.chars().count() as f32, y],
            alto: 30.0,
            certeza,
        }
    }

    fn frase(v: &[Palavra]) -> String {
        v.iter()
            .map(|p| p.texto.clone() + if p.fim_da_linha { "|" } else { " " })
            .collect()
    }

    #[test]
    fn fica_a_leitura_mais_segura_de_cada_lugar() {
        let r = fundir(
            vec![
                vec![
                    p("ESTADO", 100.0, 100.0, 95.0),
                    p("D0", 240.0, 100.0, 40.0),
                    p("BIO", 100.0, 200.0, 62.0),
                ],
                vec![
                    p("DO", 240.0, 102.0, 93.0),
                    p("RIO", 100.0, 201.0, 91.0),
                    p("CIVIL", 180.0, 199.0, 88.0),
                ],
            ],
            0.0,
        );
        assert_eq!(frase(&r), "ESTADO DO|RIO CIVIL|");
        assert!(r[1].de[1] - r[0].de[1] < 2.1 && r[0].alto == r[1].alto);
    }

    #[test]
    fn dois_leitores_de_acordo_vencem_um_seguro() {
        let v = || {
            vec![
                vec![p("RIO", 100.0, 100.0, 60.0)],
                vec![p("R10", 100.0, 100.0, 85.0), p("7", 400.0, 100.0, 50.0)],
                vec![p("RIO.", 100.0, 101.0, 62.0), p("9", 400.0, 100.0, 50.0)],
            ]
        };
        assert_eq!(frase(&fundir(v(), 30.0)), "RIO.|");
        assert_eq!(frase(&fundir(v(), 0.0)), "R10|");
    }

    #[test]
    fn sujeira_sai_e_linha_nova_entra_no_lugar_certo() {
        let r = fundir(
            vec![
                vec![
                    p("Primeira", 100.0, 100.0, 90.0),
                    p("Terceira", 100.0, 300.0, 90.0),
                    p("ur", 600.0, 300.0, 65.0),
                    p("=", 600.0, 100.0, 99.0),
                ],
                vec![
                    p("Segunda", 100.0, 200.0, 85.0),
                    p("Alto", 100.0, 20.0, 85.0),
                    p("mancha", 100.0, 400.0, 30.0),
                ],
            ],
            0.0,
        );
        assert_eq!(frase(&r), "Alto|Primeira|Segunda|Terceira|");
    }

    #[test]
    fn colunas_seguem_a_ordem_da_primeira_passada() {
        let r = fundir(
            vec![
                vec![
                    p("um", 100.0, 100.0, 90.0),
                    p("dois", 100.0, 200.0, 50.0),
                    p("tres", 900.0, 100.0, 90.0),
                    p("quatro", 900.0, 200.0, 90.0),
                ],
                vec![p("dois", 100.0, 200.0, 90.0)],
            ],
            0.0,
        );
        assert_eq!(frase(&r), "um|dois|tres|quatro|");
    }

    #[test]
    fn colunas_que_a_primeira_passada_nao_viu() {
        let mut v = vec![p(
            "titulo_de_ponta_a_ponta_da_folha_inteira",
            100.0,
            50.0,
            90.0,
        )];
        for (i, y) in [100.0, 150.0, 200.0].into_iter().enumerate() {
            v.push(p(&format!("dir{i}"), 600.0, y - 4.0, 90.0));
            v.push(p(&format!("esq{i}"), 100.0, y, 90.0));
        }
        v.push(p(
            "rodape_de_ponta_a_ponta_da_folha_inteira",
            100.0,
            250.0,
            90.0,
        ));
        let r = frase(&fundir(vec![vec![], v], 0.0));
        let nomes: Vec<&str> = r.split('|').map(|t| &t[..t.len().min(6)]).collect();
        assert_eq!(
            nomes,
            ["titulo", "esq0", "esq1", "esq2", "dir0", "dir1", "dir2", "rodape", ""]
        );
    }

    #[test]
    fn texto_de_lado_tambem_forma_linha() {
        let v = |t: &str, y: f32| Palavra {
            de: [500.0, y],
            ate: [500.0, y + 100.0],
            ..p(t, 0.0, 0.0, 90.0)
        };
        assert_eq!(
            frase(&fundir(vec![vec![v("de", 100.0), v("lado", 220.0)]], 0.0)),
            "de lado|"
        );
    }
}
