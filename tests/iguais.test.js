const { test } = require('node:test');
const { deepStrictEqual: deep, ok } = require('node:assert');
const A = require('../src/abnt.js'), { casos, vinte } = require('./nomes-iguais.json');

test('as fichas gravadas continuam dando os mesmos nomes', () => {
  ok(casos.length > 200);
  for (const [tipo, modelo, ficha, pasta, nome, livre] of casos) {
    const n = A.nomear(tipo, modelo, ficha, {}, pasta).nome;
    deep([n, A.semConflito(n, [n.toLocaleUpperCase('pt-BR').normalize('NFD')])], [nome, livre]);
  }
});
test('nenhum nome gravado quebra as regras do Windows', () => {
  for (const n of [...casos.flatMap(c => [c[4]]), ...vinte]) ok(!/["*:<>?\/\\|\u0000-\u001f]/.test(n) && !/[. ]$/.test(n) && n.length <= 180, n);
});
