/* Arrumação do texto que a pessoa traz da página para a ficha. */
const { test } = require('node:test');
const { strictEqual: eq, ok } = require('node:assert');
const { TIPOS } = require('../src/abnt.js');
const campos = import('../src/campos.js');

test('junta linhas e desfaz a palavra cortada', async () => {
  const { limparTrecho } = await campos;
  eq(limparTrecho('Queijo e obrigação\nnatural'), 'Queijo e obrigação natural');
  eq(limparTrecho('respon-\nsabilidade'), 'responsabilidade');
  eq(limparTrecho('OBRI\u0002\nGAÇÃO'), 'OBRIGAÇÃO');
  eq(limparTrecho('p. 45-\n71'), 'p. 45- 71', 'número não é palavra cortada');
  eq(limparTrecho('luso-brasileiro'), 'luso-brasileiro');
  eq(limparTrecho('obrigac\u0327a\u0303o'), 'obrigação');
});
test('maiúsculas de folha de rosto', async () => {
  const { arrumarCaixa } = await campos;
  eq(arrumarCaixa('autores', 'ULPIANO DA SILVA ROEDOR'), 'Ulpiano da Silva Roedor');
  eq(arrumarCaixa('autores', "INÊS D'ÁVILA-FARELO"), "Inês D'Ávila-Farelo");
  eq(arrumarCaixa('titulo', 'TRATADO DAS TOCAS'), 'Tratado das tocas');
  eq(arrumarCaixa('titulo', 'O fato do gato'), 'O fato do gato');
  eq(arrumarCaixa('autores', 'BRASIL'), 'BRASIL', 'uma palavra só pode ser entidade');
  eq(arrumarCaixa('ano', '1995'), '1995'); eq(arrumarCaixa('caso', 'RESP 123 RJ'), 'RESP 123 RJ');
});
test('autores se somam, os outros campos se trocam', async () => {
  const { levar } = await campos;
  eq(levar('autores', 'Clara Bigodes', 'MIGUEL TOCA'), 'Clara Bigodes; Miguel Toca');
  eq(levar('autores', 'Clara Bigodes;', 'Clara Bigodes'), 'Clara Bigodes;');
  eq(levar('titulo', 'antigo', 'novo'), 'novo'); eq(levar('orgs', '', 'Marta Celeiro'), 'Marta Celeiro');
});
test('larguras e campos comuns existem no motor, e nenhuma ficha passa de seis linhas', async () => {
  const { LARGURA, COMUNS } = await campos;
  const todos = new Set(Object.values(TIPOS).flatMap(t => t.campos.map(c => c[0])));
  for (const k of COMUNS) ok(todos.has(k), k);
  for (const [t, l] of Object.entries(LARGURA)) {
    for (const k of Object.keys(l)) ok(TIPOS[t].campos.some(c => c[0] === k), t + '.' + k);
    let linhas = 1, usado = 0; for (const [k] of TIPOS[t].campos) { const n = l[k] || 3; if (usado + n > 6) { linhas++; usado = 0; } usado += n; }
    ok(linhas <= 6, `${t}: ${linhas} linhas`);
  }
});
