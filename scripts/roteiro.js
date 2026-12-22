/* Roda dentro da janela do app de teste e faz o que uma pessoa faria: escolhe cada PDF, preenche a ficha, renomeia
   os 20 e desfaz os 20. Quem confere o disco é o programa de fora (conferir-windows.mjs ou conferir-mac.mjs). */
window.roteiro = (() => {
  const $ = id => document.getElementById(id), espera = ms => new Promise(ok => setTimeout(ok, ms));
  const ate = async (o, f, ms = 15000) => { const fim = Date.now() + ms; while (!f()) { if (Date.now() > fim) throw new Error('demorou demais: ' + o + ' | ' + $('porque').textContent + ' | ' + $('recado').textContent + ' | ' + $('dTitulo').textContent); await espera(20); } };
  const poe = (id, v) => { const c = $(id); c.value = v; c.dispatchEvent(new Event(c.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true })); };
  const itens = () => [...$('filas').children], nome = li => li.querySelector('span').textContent, item = n => itens().find(li => nome(li) === n);
  const escolhe = async n => { item(n).querySelector('.escolhe').click(); await ate('escolher ' + n, () => item(n).classList.contains('sel')); };
  const pagina = n => ate('página de ' + n, () => $('recado').hidden && $('tela').width > 1 && $('totalPag').textContent);
  const r = [], confere = (ok, t) => r.push([!!ok, t]);
  return {
    r,
    async entrada() {
      await ate('a lista', () => itens().length === 20);
      confere(true, 'os 20 PDFs entraram na lista');
      await escolhe('scan_0041.pdf'); await pagina('scan_0041'); await ate('sugestões', () => !$('usarTodas').hidden);
      confere($('totalPag').textContent === 'de 3', 'mostra a página e o total');
      confere($('c-autores').value === '' && $('c-autores').placeholder === 'Ulpiano Roedor', 'a sugestão aparece e não se aplica sozinha');
      $('usarTodas').click(); poe('c-subtitulo', 'ensaio sobre o adimplemento'); poe('c-cidade', 'Rio de Janeiro');
      confere(!$('aplicar').disabled && /^Sem ano\./.test($('porque').textContent), 'sem o ano, avisa e deixa renomear');
      poe('c-ano', '1995');
      confere($('nome').textContent === 'ROEDOR, Ulpiano. Queijo e obrigação natural - ensaio sobre o adimplemento. Rio de Janeiro, 1995.pdf', 'nome esperado: ' + $('nome').textContent);
      await escolhe('pagina_deitada.pdf'); await ate('deitada', () => $('tela').width > $('tela').height); confere(true, 'página girada aparece deitada');
      await escolhe('com_senha.pdf'); await ate('pedido de senha', () => $('senha'));
      $('senha').value = 'errada'; document.querySelector('[data-faz=senha]').click(); await ate('recusa', () => /não confere/.test($('recado').textContent));
      $('senha').value = 'queijo'; document.querySelector('[data-faz=senha]').click(); await pagina('com_senha'); confere(true, 'PDF com senha: recusa a errada e abre com a certa');
      await escolhe('scan_0041.pdf'); confere($('c-ano').value === '1995', 'a ficha preenchida continua lá');
    },
    async renomeia() {
      const nomes = itens().map(nome);
      for (const [i, n] of nomes.entries()) {
        await escolhe(n);
        // As duas últimas fichas são iguais de propósito, para ver o "(2)". Uma é peça, com outros campos, e outra só diz o que é.
        if (i === 3) { poe('tipo', 'peca'); await ate('tipo', () => $('c-especie')); poe('c-especie', 'Contestação'); poe('c-partes', 'Roedor x Celeiro'); poe('c-data', '15/3/2026'); }
        else if (i === 4) { poe('tipo', 'outro'); await ate('tipo', () => $('c-descricao')); poe('c-descricao', 'Carteira de identidade'); }
        else if (n !== 'scan_0041.pdf') { poe('c-autores', 'Clara Bigodes; Miguel Toca'); poe('c-titulo', i > 17 ? 'A posse: do "queijo"?' : `Título ${i}: um/dois`); poe('c-ano', '2003'); }
        await ate('botão pronto em ' + n, () => !$('aplicar').disabled); const antes = itens().filter(l => l.querySelector('small').textContent === 'Renomeado').length;
        $('aplicar').click(); await ate('renomear ' + n, () => itens().filter(l => l.querySelector('small').textContent === 'Renomeado').length === antes + 1);
      }
      return JSON.stringify(itens().map(nome));
    },
    async desfaz() {
      for (let i = 0; i < 20; i++) { const quantos = itens().filter(l => l.querySelector('small').textContent === 'Renomeado').length; await ate('desfazer ' + i, () => !$('desfazer').disabled); $('desfazer').click(); await ate('volta ' + i, () => itens().filter(l => l.querySelector('small').textContent === 'Renomeado').length === quantos - 1); }
      await ate('fim', () => $('desfazer').disabled); return JSON.stringify(itens().map(nome));
    }
  };
})();
