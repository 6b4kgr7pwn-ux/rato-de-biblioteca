/* Roda dentro da janela do app de teste e faz o que uma pessoa faria: escolhe cada PDF, preenche a ficha, renomeia
   os 20 e desfaz os 20. Quem confere o disco é o programa de fora (conferir-windows.mjs ou conferir-mac.mjs). */
window.roteiro = (() => {
  const $ = id => document.getElementById(id);
  // Com a tela bloqueada, o Mac atrasa os relógios da janela escondida e a põe para dormir. Conversar com o Rust a mantém acordada.
  const acorda = () => window.__TAURI_INTERNALS__.invoke('diagnostico', { mensagem: 'esperando' });
  const espera = async ms => { if (!document.hidden) return new Promise(ok => setTimeout(ok, ms)); for (const fim = Date.now() + ms; Date.now() < fim;) await acorda(); };
  const ate = async (o, f, ms = 15000) => { const fim = Date.now() + ms; while (!f()) { if (Date.now() > fim) throw new Error('demorou demais: ' + o + ' | ' + $('porque').textContent + ' | ' + $('recado').textContent + ' | ' + $('dTitulo').textContent); await espera(20); } };
  const poe = (id, v) => { const c = $(id); c.value = v; c.dispatchEvent(new Event(c.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true })); };
  // Os PDFs fotografados ficam em outra pasta e só entram na parte do OCR.
  const todos = () => [...$('filas').children], nome = li => li.querySelector('span').textContent, itens = () => todos().filter(li => !/^(Página|Carteira) fotografada/.test(nome(li))), item = n => todos().find(li => nome(li) === n);
  const escolhe = async n => { item(n).querySelector('.escolhe').click(); await ate('escolher ' + n, () => item(n).classList.contains('sel')); };
  const pagina = n => ate('página de ' + n, () => $('recado').hidden && $('tela').width > 1 && $('totalPag').textContent);
  const r = [], confere = (ok, t) => r.push([!!ok, t]);
  return {
    r, espera,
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
    /* As mesmas fichas têm de dar os mesmos nomes no Mac e no Windows: a lista vem de tests/nomes-iguais.json. */
    nomesIguais(casos) {
      const outros = casos.filter(([tipo, modelo, ficha, pasta, nome, livre]) => { const n = ABNT.nomear(tipo, modelo, ficha, {}, pasta).nome; return n !== nome || ABNT.semConflito(n, [n.toLocaleUpperCase('pt-BR').normalize('NFD')]) !== livre; });
      confere(casos.length > 200 && !outros.length, `${casos.length} fichas dão os mesmos nomes no Mac e no Windows` + outros.slice(0, 5).map(o => `\n         esperado: ${o[4]}\n         aqui:     ${ABNT.nomear(o[0], o[1], o[2], {}, o[3]).nome}`).join(''));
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
    },
    // Antes desta parte, o programa de fora põe dois arquivos em Temporários e prende um deles. Antes da outra, ele o solta.
    async infoPreso() {
      await ate('os dois itens na aba Info', () => { $('t-info').click(); return /Temporários\s*Usados[^|]*2 itens/.test($('guardado').textContent); });
      confere(/historico\.json/.test($('guardado').textContent) && /Rato de Biblioteca$/.test($('ondeFica').textContent), 'Info: ' + [...$('guardado').rows].map(l => l.innerText.replace(/\s+/g, ' ')).join(' | '));
      const cabe = c => c.scrollHeight <= c.clientHeight; confere(cabe($('info')) && cabe(document.querySelector('.guarda')), `a aba Info cabe sem rolar (sobram ${Math.round($('info').getBoundingClientRect().bottom - $('info').lastElementChild.getBoundingClientRect().bottom)}, janela ${innerWidth} x ${innerHeight})`);
      $('esvaziar').click(); await ate('aviso do que ficou', () => $('dialogo').open); const t = $('dCorpo').textContent;
      confere(/preso.b\.pdf está (bloqueado ou protegido|aberto em outro programa)\./.test(t) && $('dTitulo').textContent === 'Um arquivo não saiu', 'diz qual ficou e por quê: ' + t); $('dBotoes').querySelector('.agir').click();
      await ate('a tabela de novo', () => /1 item/.test($('guardado').textContent)); return 'feito';
    },
    async infoSolto() {
      $('guardado').textContent = ''; $('t-info').click(); await ate('botão de esvaziar', () => $('esvaziar') && !$('esvaziar').disabled); $('esvaziar').click();
      await ate('esvaziar', () => /no fim\s*Vazio/.test($('guardado').textContent)); confere($('esvaziar').disabled && !$('dialogo').open, 'solto o arquivo, “Esvaziar agora” limpa tudo'); $('t-renomear').click(); return 'feito';
    },
    async ocr() {
      const linha = n => [...$('ocrFilas').children].find(li => li.querySelector('b').textContent === n), diz = n => linha(n)?.querySelector('small').textContent ?? '', foto = 'Página fotografada.pdf';
      await escolhe(foto); await pagina(foto); await ate('aviso de imagem', () => !$('soImagem').hidden);
      $('irOcr').click(); await ate('exame', () => /sem texto/.test(diz(foto)));
      confere(!$('ocr').hidden && linha(foto).querySelector('input').checked && $('ocrFilas').querySelectorAll('input:checked').length === 1, 'página só de imagem oferece o OCR, com o arquivo já marcado');
      await ate('exame dos outros', () => [...$('ocrFilas').children].every(li => !/Olhando/.test(li.textContent)), 30000);
      confere(/Já tem texto/.test(diz('scan_0041.pdf')) && /senha|sem texto|Já tem/.test(diz('com_senha.pdf')), 'diz o que cada PDF tem');
      $('ocrIr').click(); await ate('andamento', () => !$('ocrBarra').hidden); $('guardado').textContent = ''; $('t-info').click(); await ate('Info durante a tarefa', () => $('esvaziar')); const livre = $('ocrBarra').hidden; confere($('esvaziar').disabled || livre, 'com uma tarefa em andamento, não deixa esvaziar' + (livre ? ' (não deu para ver: terminou antes)' : '')); $('t-ocr').click(); await ate('OCR', () => $('ocrBarra').hidden, 60000);
      confere(/^Pronto: 3 páginas viraram texto/.test(diz(foto)), 'OCR: ' + diz(foto)); confere(/^Terminei\. 1 cópia criada/.test($('ocrTexto').textContent), $('ocrTexto').textContent);
      $('ocrNomear').click(); await pagina('a cópia'); await ate('palavras', () => $('texto').children.length > 5);
      confere(!$('renomear').hidden && /Ulpiano Roedor/.test($('texto').textContent) && /Tratado das tocas/.test($('texto').textContent), 'a cópia abre em Renomear, e o texto dela é clicável: ' + $('texto').textContent.slice(0, 60));
      // Documento fotografado, de lado e com fundo estampado: só sai certo se o segundo leitor vier no pacote.
      const carteira = 'Carteira fotografada.pdf'; $('t-ocr').click(); await ate('carteira na lista', () => linha(carteira));
      for (const li of $('ocrFilas').children) { const c = li.querySelector('input'); if (c && c.checked !== (li === linha(carteira))) c.click(); }
      await ate('botão', () => !$('ocrIr').disabled); $('ocrIr').click(); await ate('andamento', () => !$('ocrBarra').hidden); await ate('OCR da carteira', () => $('ocrBarra').hidden, 60000);
      confere(/^Pronto: 1 página virou texto/.test(diz(carteira)), 'página difícil: ' + diz(carteira));
      // A chave de leitores: o que não serve para o idioma avisa e não começa, e um leitor sozinho dá conta da mesma página.
      const muda = (c, v) => { if (c.type === 'checkbox') c.checked = v; else c.value = v; c.dispatchEvent(new Event('change', { bubbles: true })); }, idioma = v => $('idiomas').querySelector(`[value=${v}]`);
      const nomes = [...$('leitor').options].map(o => o.textContent); confere($('leitor').value === 'auto' && /^Tesseract OCR \d+\.\d+/.test(nomes[1]) && /PP-OCRv5/.test(nomes[2]) && nomes.length === (/Mac/.test(navigator.userAgent) ? 5 : 3), 'leitores: ' + nomes.join(', '));
      const caixa = linha(carteira).querySelector('input'); if (!caixa.checked) caixa.click(); muda($('leitor'), 'paddle'); muda(idioma('grc'), true); muda(idioma('por'), false);
      confere($('ocrIr').disabled && /não conhece grego antigo/.test($('notaLeitor').textContent), 'leitor que não serve não começa: ' + $('notaLeitor').textContent);
      muda(idioma('por'), true); muda(idioma('grc'), false); await ate('botão com um leitor só', () => !$('ocrIr').disabled); $('ocrIr').click(); await ate('andamento', () => !$('ocrBarra').hidden); await ate('OCR com um leitor só', () => $('ocrBarra').hidden, 60000);
      confere(/^Pronto: 1 página virou texto/.test(diz(carteira)), 'só com o PaddleOCR: ' + diz(carteira)); muda($('leitor'), 'auto');
      $('t-renomear').click(); await escolhe('Carteira fotografada (OCR).pdf'); await pagina('a carteira'); await ate('palavras da carteira', () => /ULPIANO/.test($('texto').textContent)); const t = $('texto').textContent;
      confere(/IDENTIFICAÇÃO/.test(t) && /NATURALIDADE/.test(t) && /NITERÓI\/RJ/.test(t), 'a carteira de lado foi lida: ' + t.slice(0, 80));
      return 'feito';
    },
    async compactar() {
      const linha = n => [...$('compFilas').children].find(li => li.querySelector('b').textContent === n), diz = n => linha(n)?.querySelector('small').textContent ?? '', foto = 'Página fotografada.pdf', copia = 'Página fotografada (OCR).pdf';
      const so = n => { for (const li of $('compFilas').children) { const c = li.querySelector('input'); if (!c.disabled && c.checked !== (li === linha(n))) c.click(); } };
      const roda = async (botao, o) => { await ate('botão de ' + o, () => !$(botao).disabled); $(botao).click(); await ate('andamento de ' + o, () => !$('compBarra').hidden); await ate(o, () => $('compBarra').hidden, 60000); };
      $('t-compactar').click(); await ate('lista de compactar', () => linha(foto) && linha(copia));
      confere(!linha(foto).querySelector('input').checked && linha(copia).querySelector('input').checked, 'com a cópia de OCR na lista, é ela que vem marcada');
      so(foto); $('modoComp').querySelector('[value=extrema]').click(); $('uniforme').click(); poe('dpi', '150');
      await ate('previsão', () => /vai para uns/.test(diz(foto)), 30000); confere(/^3 páginas, \d+ DPI/.test(diz(foto)) && /B$/.test($('mbDepois').textContent), 'previsão: ' + diz(foto));
      await roda('compIr', 'compactar'); confere(/^Pronto: de .+ menor\. Páginas escaneadas em 150 DPI/.test(diz(foto)), 'compactar: ' + diz(foto)); confere(/^Terminei\. 1 cópia criada/.test($('compTexto').textContent), $('compTexto').textContent);
      $('compNomear').click(); await pagina('a cópia leve'); confere(!$('renomear').hidden && $('filas').querySelector('.sel span').textContent === 'Página fotografada (compactado).pdf', '“Dar nome à cópia” abre a cópia leve em Renomear'); $('t-compactar').click(); await ate('volta', () => linha(foto));
      so(foto); await roda('expMd', 'exportar'); confere(/^Nenhuma página tem texto/.test(diz(foto)) && /Fazer OCR/.test(linha(foto).textContent), 'sem texto, oferece o OCR: ' + diz(foto));
      so(copia); await roda('expMd', 'exportar'); confere(/^Texto gravado em “Página fotografada \(OCR\)\.md”/.test(diz(copia)), 'exportar: ' + diz(copia));
      return 'feito';
    }
  };
})();
