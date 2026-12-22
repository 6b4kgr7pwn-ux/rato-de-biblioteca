const { test } = require('node:test');
const eq = require('node:assert').strictEqual;
const ok = require('node:assert').ok;
const deep = require('node:assert').deepStrictEqual;
const A = require('../src/abnt.js');
const PROIBIDOS = /["*:<>?\/\\|\u0000-\u001f]/;

const livro = { autores: 'Ulpiano Roedor', titulo: 'Queijo e obrigação natural', subtitulo: 'ensaio sobre o adimplemento', edicao: '2', cidade: 'Rio de Janeiro', editora: 'Sótão', ano: '1995' };
const cap = { autores: 'Clara Bigodes; Miguel Toca', titulo: 'A posse do queijo', orgs: 'Marta Celeiro', livro: 'Direito das coisas miúdas', edicao: '3', cidade: 'São Paulo', editora: 'Migalha', ano: '2003', paginas: '45 – 71' };
const art = { autores: 'Inês Farelo', titulo: 'Nexo causal e ratoeiras', revista: 'Revista de Direito dos Sótãos', cidade: 'Curitiba', volume: '12', numero: '3', paginas: '88-109', periodo: 'jul./set.', ano: '1997' };
const n = (t, m, f, o, p) => A.nomear(t, m, f, o, p).nome;

test('livro nos três modelos', () => {
  eq(n('livro', 'enxuto', livro), 'ROEDOR, Ulpiano. Queijo e obrigação natural, 1995.pdf');
  eq(n('livro', 'medio', livro), 'ROEDOR, Ulpiano. Queijo e obrigação natural - ensaio sobre o adimplemento. Rio de Janeiro, 1995.pdf');
  eq(n('livro', 'completo', livro), 'ROEDOR, Ulpiano. Queijo e obrigação natural - ensaio sobre o adimplemento. 2. ed. Rio de Janeiro. Sótão, 1995.pdf');
});
test('capítulo de livro', () => {
  eq(n('capitulo', 'enxuto', cap), 'BIGODES, Clara; TOCA, Miguel. A posse do queijo. In CELEIRO, Marta. Direito das coisas miúdas, 2003.pdf');
  eq(n('capitulo', 'medio', cap), 'BIGODES, Clara; TOCA, Miguel. A posse do queijo. In CELEIRO, Marta (org.). Direito das coisas miúdas. São Paulo, 2003, p. 45-71.pdf');
  eq(n('capitulo', 'completo', cap), 'BIGODES, Clara; TOCA, Miguel. A posse do queijo. In CELEIRO, Marta (org.). Direito das coisas miúdas. 3. ed. São Paulo. Migalha, 2003, p. 45-71.pdf');
});
test('artigo de periódico', () => {
  eq(n('artigo', 'medio', art), 'FARELO, Inês. Nexo causal e ratoeiras. Revista de Direito dos Sótãos, v. 12, n. 3, p. 88-109, 1997.pdf');
  eq(n('artigo', 'completo', art), 'FARELO, Inês. Nexo causal e ratoeiras. Revista de Direito dos Sótãos, Curitiba, v. 12, n. 3, p. 88-109, jul.-set. 1997.pdf');
});
test('tese', () => {
  const t = { autores: 'Miguel Toca', titulo: 'O fato do gato', trabalho: 'Tese', programa: 'Direito', faculdade: 'Faculdade de Direito', instituicao: 'Universidade do Porão', cidade: 'Niterói', ano: '2021' };
  eq(n('tese', 'medio', t), 'TOCA, Miguel. O fato do gato. Tese (Doutorado), Universidade do Porão, 2021.pdf');
  eq(n('tese', 'completo', t), 'TOCA, Miguel. O fato do gato. Tese (Doutorado em Direito) - Faculdade de Direito, Universidade do Porão, Niterói, 2021.pdf');
});
test('legislação', () => {
  const l = { jurisdicao: 'Brasil', norma: 'Lei n. 10.406', data: '10 de janeiro de 2002', apelido: 'Código Civil', publicacao: 'Diário Oficial da União, 11 jan. 2002' };
  eq(n('legislacao', 'enxuto', l), 'BRASIL. Lei n. 10.406, 2002.pdf');
  eq(n('legislacao', 'medio', l), 'BRASIL. Lei n. 10.406, de 10 de janeiro de 2002. Código Civil.pdf');
  eq(n('legislacao', 'completo', l), 'BRASIL. Lei n. 10.406, de 10 de janeiro de 2002. Código Civil. Diário Oficial da União, 11 jan. 2002.pdf');
});
test('jurisprudência e peça', () => {
  const j = { jurisdicao: 'Brasil', tribunal: 'Superior Tribunal de Justiça', orgao: '3. Turma', caso: 'REsp n. 0.000.000/RJ', tema: 'Ratoeira defeituosa', relator: 'Min. Fulano de Tal', data: '15 mar. 2026' };
  eq(n('jurisprudencia', 'medio', j), 'BRASIL. Superior Tribunal de Justiça. REsp n. 0.000.000-RJ. Rel. Min. Fulano de Tal, 15 mar. 2026.pdf');
  eq(n('jurisprudencia', 'completo', j), 'BRASIL. Superior Tribunal de Justiça (3. Turma). REsp n. 0.000.000-RJ. Ratoeira defeituosa. Rel. Min. Fulano de Tal, j. 15 mar. 2026.pdf');
  const p = { especie: 'Contestação', partes: 'Roedor x Celeiro Ltda.', processo: '0000000-00.0000.0.00.0000', data: '15 mar. 2026' };
  eq(n('peca', 'completo', p), 'Contestação. Roedor x Celeiro Ltda. Processo 0000000-00.0000.0.00.0000. 15 mar. 2026.pdf');
});
test('sobrenomes', () => {
  const c = A.PADRAO.compostos;
  eq(A.autor('Maria Celina Bodin de Moraes', c), 'BODIN DE MORAES, Maria Celina');
  eq(A.autor('Maria Celina Bodin de Moraes', []), 'MORAES, Maria Celina Bodin de');
  eq(A.autor('João da Silva Filho', c), 'SILVA FILHO, João da');
  eq(A.autor('pontes de miranda, Francisco', c), 'PONTES DE MIRANDA, Francisco');
  eq(A.autor('BRASIL', c), 'BRASIL');
  eq(A.autor('Superior', c), 'SUPERIOR');
});
test('quatro autores viram et al., sem ponto duplo', () => {
  const f = { ...livro, autores: 'Ana A; Bia B; Caio C; Davi D' };
  eq(n('livro', 'enxuto', f), 'A, Ana et al. Queijo e obrigação natural, 1995.pdf');
  eq(A.autores('Ana A; Bia B; Caio C'), 'A, Ana; B, Bia; C, Caio');
});
test('caracteres proibidos nunca sobrevivem', () => {
  const feio = 'a: b/c \\ d | e * f ? g "h" < i > \u200b\u00a0j';
  for (const t of Object.keys(A.TIPOS)) for (const m of Object.keys(A.MODELOS)) {
    const f = Object.fromEntries(A.TIPOS[t].campos.map(([k]) => [k, feio]));
    const r = n(t, m, f);
    ok(!PROIBIDOS.test(r), r); ok(!/\s{2}|^\s|\s\.pdf$|\.\.pdf$/.test(r), r);
  }
  eq(A.limpar('Título: subtítulo'), 'Título - subtítulo');
  eq(A.limpar('jan./abr.'), 'jan.-abr');
  eq(A.limpar('O que é a "propriedade"?'), 'O que é a “propriedade”');
});
test('nomes reservados', () => {
  eq(A.proteger('CON'), '_CON'); eq(A.proteger('~$rascunho'), 'rascunho'); eq(A.proteger('.lock'), 'lock'); eq(A.proteger('a_vti_b'), 'avtib');
});
test('acentos decompostos do macOS viram NFC', () => eq(A.limpar('obrigac\u0327a\u0303o'), 'obrigação'));
test('limites: corta na ordem e avisa', () => {
  const longo = { ...livro, titulo: 'Tratado das obrigações dos roedores '.repeat(6), subtitulo: 'com notas '.repeat(10) };
  const r = A.nomear('livro', 'completo', longo);
  ok(r.nome.length <= 180, String(r.nome.length)); ok(r.medida.cabe); deep(r.cortes.slice(0, 2), ['subtítulo', 'editora']);
  ok(r.nome.includes('1995')); ok(r.nome.startsWith('ROEDOR, Ulpiano.'));
  const fundo = '/Users/x/Library/CloudStorage/OneDrive-Pessoal/' + 'Pasta comprida/'.repeat(9);
  const s = A.nomear('livro', 'completo', livro, {}, fundo);
  ok(s.medida.windows <= 260, JSON.stringify(s.medida)); ok(s.cortes.length > 0);
});
test('grego conta bytes, não só letras', () => {
  const g = { autores: 'Ἀριστοτέλης', titulo: 'Ἠθικὰ Νικομάχεια '.repeat(9), ano: '1894' };
  const r = A.nomear('livro', 'enxuto', g); ok(r.medida.bytes <= 255, String(r.medida.bytes));
});
test('caminho relativo ao OneDrive', () => {
  eq(A.relativo('/Users/x/Library/CloudStorage/OneDrive-Pessoal/Livros/Civil'), 'Livros/Civil');
  eq(A.relativo('C:\\Users\\x\\OneDrive - UERJ\\Tese'), 'Tese');
});
test('conflito ignora maiúsculas', () => {
  eq(A.semConflito('a.pdf', ['A.pdf', 'a (2).pdf']), 'a (3).pdf'); eq(A.semConflito('b.pdf', ['a.pdf']), 'b.pdf');
});
test('campos obrigatórios em falta', () => deep(A.nomear('livro', 'medio', { titulo: 'X' }).faltam, ['autores', 'ano']));
test('sugestões por regra', () => {
  deep(A.sugerir('ROEDOR, Ulpiano. Queijo e obrigação, 1995.pdf').map(s => [s.campo, s.valor]), [['autores', 'ROEDOR, Ulpiano'], ['titulo', 'Queijo e obrigação'], ['ano', '1995']]);
  deep(A.sugerir('scan_0041.pdf', { titulo: 'Microsoft Word - versao3.doc', autor: 'user' }), []);
  eq(A.sugerir('x.pdf', { titulo: 'QUEIJO E OBRIGAÇÃO' })[0].valor, 'Queijo e obrigação');
  deep(A.sugerir('x (1).pdf', { titulo: 'Nexo causal', autor: 'Inês Farelo' }).map(s => s.campo), ['titulo', 'autores']);
});
