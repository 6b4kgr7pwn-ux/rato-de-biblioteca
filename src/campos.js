/* Regras da ficha que não dependem da tela: largura dos campos e arrumação do texto trazido da página. */

/** Quantas das seis colunas da ficha cada campo ocupa. O que não está aqui ocupa três. */
export const LARGURA = {
  livro: { autores: 6, titulo: 6, subtitulo: 6, edicao: 2, cidade: 4, editora: 4, ano: 2 },
  capitulo: { autores: 6, titulo: 6, cidade: 2, editora: 2, edicao: 2 },
  artigo: { autores: 6, titulo: 6, volume: 2, numero: 2, paginas: 2, cidade: 2, periodo: 2, ano: 2 },
  tese: { autores: 6, titulo: 6, subtitulo: 6 },
  legislacao: { norma: 6, apelido: 6, publicacao: 6 },
  jurisprudencia: { tema: 6 },
  peca: { partes: 6, processo: 6 },
  outro: { descricao: 6, pessoa: 6, detalhe: 6 }
};

/** Exemplo que aparece, em cinza, no campo vazio. */
export const EXEMPLO = {
  autores: 'Separe por ponto e vírgula', orgs: 'Separe por ponto e vírgula', edicao: 'ex.: 2', ano: 'ex.: 1995', paginas: 'ex.: 45-71', periodo: 'ex.: jul./set.', volume: 'ex.: 12', numero: 'ex.: 3',
  data: 'ex.: 15 mar. 2026', norma: 'ex.: Lei n. 10.406', jurisdicao: 'ex.: Brasil', especie: 'ex.: Contestação', caso: 'ex.: REsp n. 1.234.567/RJ', tribunal: 'ex.: Superior Tribunal de Justiça',
  descricao: 'ex.: Carteira de identidade', pessoa: 'ex.: Clara Bigodes', detalhe: 'ex.: frente e verso'
};

/** Dados que costumam ser iguais em vários arquivos, como capítulos do mesmo livro. */
export const COMUNS = ['autores', 'orgs', 'livro', 'livroSubtitulo', 'edicao', 'cidade', 'editora', 'ano', 'revista', 'volume', 'numero', 'instituicao', 'faculdade', 'programa', 'jurisdicao', 'tribunal', 'processo', 'partes', 'pessoa'];

const PESSOAS = new Set(['autores', 'orgs', 'relator', 'pessoa']), LIGA = /^(da|das|de|del|della|der|di|do|dos|du|e|la|le|van|von|y)$/i;
const maiusc = s => s.toLocaleUpperCase('pt-BR'), minusc = s => s.toLocaleLowerCase('pt-BR');

/** Junta as linhas de um trecho selecionado e desfaz a palavra cortada no fim da linha. */
export const limparTrecho = t => String(t).normalize('NFC')
  .replace(/(?<=\p{Ll})[\u0002\u00ad\u2010-]\s*\n\s*(?=\p{Ll})|(?<=\p{Lu})[\u0002\u00ad\u2010-]\s*\n\s*(?=\p{Lu})/gu, '')
  .replace(/[\u0000-\u0008\u000e-\u001f\u00ad]/g, '')
  .replace(/\s+/g, ' ').trim();

/** Folha de rosto costuma vir toda em maiúsculas. Nome de pessoa vira "Ulpiano Roedor" e título vira "Queijo e obrigação". */
export function arrumarCaixa(campo, t) {
  if (t !== maiusc(t) || t === minusc(t) || !/\s/.test(t)) return t;
  if (PESSOAS.has(campo)) return t.split(' ').map((p, i) => i && LIGA.test(p) ? minusc(p) : minusc(p).replace(/(^|[-'’.])(\p{L})/gu, (_, a, b) => a + maiusc(b))).join(' ');
  if (/titulo|livro|tema|apelido|descricao|detalhe/i.test(campo)) return minusc(t).replace(/\p{L}/u, maiusc);
  return t;
}

/** Leva um trecho para o campo. Em autores e organizadores, soma ao que já está lá; nos outros, substitui. */
export function levar(campo, atual, trecho) {
  const novo = arrumarCaixa(campo, limparTrecho(trecho)), antes = String(atual || '').trim();
  if (!antes || !['autores', 'orgs'].includes(campo)) return novo;
  return antes.split(';').some(a => a.trim() === novo) ? antes : antes.replace(/;$/, '') + '; ' + novo;
}
