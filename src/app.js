'use strict';
{
const $ = i => document.getElementById(i), esc = s => String(s).replace(/[&<>"']/g, c => '&#' + c.charCodeAt(0) + ';');
const num = n => n.toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/* ---------- Mascotes em pixels, desenhados aqui ---------- */
const COR = { K: '#1b1c28', G: '#8f95a3', L: '#c9cdd6', P: '#f0a3b1', W: '#fff', E: '#1b1c28', S: '#5a2c12', B: '#b5302b', D: '#86201d', C: '#fff6d8', Y: '#ffc83d', O: '#d98f0a', N: '#13138a', M: '#2a2fc0', T: '#0a7c7a' };
const RATO = [
'...KKKKK........KKKKK...','..KGGGGGK......KGGGGGK..','.KGGPPPGGK....KGGPPPGGK.','.KGPPPPPGK....KGPPPPPGK.','.KGPPPPPGKKKKKKGPPPPPGK.','.KGGPPPGGGGGGGGGGPPPGGK.',
'..KGGGGGGGGGGGGGGGGGGK..','...KKGGGGGGGGGGGGGGKK...','....KSSSSSGGGGSSSSSK....','....KSWWWSSSSSSWWWSK....','....KSWEWSGGGGSWEWSK....','....KSWEWSGGGGSWEWSK....',
'....KSSSSSGGGGSSSSSK....','.K..KGGLLLLPPLLLLGGK..K.','..KKKGLLLLLPPLLLLLGKKK..','.K..KGLLLLLKKLLLLLGK..K.','.....KGLLLKLLKLLLGK.....','..KKKKKKGGLLLLGGKKKKKK..',
'.KBBBBBBKKGGGGKKBBBBBBK.','.KBCCCCCCBKGGKBCCCCCCBK.','.KBCCCCCCCBKKBCCCCCCCBK.','.KPPCCCCCCBDDBCCCCCCPPK.','.KBCCCCCCCBDDBCCCCCCCBK.','.KKKKKKKKKKKKKKKKKKKKKK.'];
const DISCO = [
'.KKKKKKKKKKKKKKKKKKKKK..','.KMMMKLLLLLLLLLLLKMMMMK.','.KMNNKLLLLLLKKKLLKNNNNK.','.KMNNKLLLLLLKKKLLKNNNNK.','.KMNNKLLLLLLKKKLLKNNNNK.','.KMNNKLLLLLLKKKLLKNNNNK.',
'.KMNNKKKKKKKKKKKKKNNNNK.','.KMNNNNNNNNNNNNNNNNNNNK.','.KMNKKKKKKKKKKKKKKKKNNK.','.KMNKYYYYYYYYYYYYYYKNNK.','.KMNKWWWWWWWWWWWWWWKNNK.','.KMNKWWEEWWWWWWEEWWKNNK.',
'KKMNKWWEEWWWWWWEEWWKNNKK','KMMNKWWEEWWWWWWEEWWKNNKM','KKMNKWWWWWWWWWWWWWWKNNKK','.KMNKWPPWEWWWWEWPPWKNNK.','.KMNKWWWWWEEEEWWWWWKNNK.','.KMNKWWWWWWWWWWWWWWKNNK.',
'.KMNKWWWWWWWWWWWWWWKNNK.','.KNNKKKKKKKKKKKKKKKKNNK.','.KKKKKKKKKKKKKKKKKKKKKK.','......KK........KK......','......KK........KK......','.....KKKK......KKKK.....'];
const pinta = (m, titulo) => { const h = m.length, w = 24; let r = '', olho = '';
  m.forEach((l, y) => { for (let x = 0; x < w;) { const c = l[x]; let n = 1; while (x + n < w && l[x + n] === c) n++; if (COR[c]) { const q = `<rect x="${x}" y="${y}" width="${n}" height="1" fill="${COR[c]}"/>`; if (c === 'E' && y > 8 && y < 14) olho += q; else r += q; } x += n; } });
  return `<svg viewBox="0 0 ${w} ${h}" ${titulo ? `role="img" aria-label="${titulo}"` : 'aria-hidden="true"'}>${m === RATO ? '<path fill="#fff" d="M6 9h3v3H6zM15 9h3v3h-3z"/>' : '<path fill="#fff" d="M7 11h2v3H7zM15 11h2v3h-2z"/>'}${r}<g class="olho">${olho}</g></svg>`; };
const MASC = { rato: ['Ratinho', RATO], disco: ['Disquete', DISCO], nada: ['Nenhum', null] };
const QUEIJO = `<svg viewBox="0 0 60 18" preserveAspectRatio="xMinYMid slice"><path fill="#1b1c28" d="M0 4h2V2h4V0h54v3h-2v3h-2v4h2v3h2v5H0z"/><path fill="#ffe08a" d="M1 5h2V3h4V1h52v1h-2v3H1z"/><path fill="#ffc83d" d="M1 6h54v5h2v3h2v3H1z"/><path fill="#d98f0a" d="M6 8h5v4H6zM18 11h7v4h-7zM31 7h4v3h-4zM42 10h7v5h-7zM1 16h58v1H1z"/><path fill="#a86a00" d="M6 8h5v1H6zM18 11h7v1h-7zM31 7h4v1h-4zM42 10h7v1h-7z"/></svg>`;

const MORDIDA = '<svg class="mordida" viewBox="0 0 3 18" preserveAspectRatio="none"><path fill="#1b1c28" d="M1 0h2v18H0v-3h1v-3H0V9h1V7H0V4h1z"/><path fill="#b9bdc4" d="M2 0h1v18H1v-3h1v-3H1V9h1V7H1V4h1z"/></svg>';

/* ---------- Exemplos fictícios ---------- */
const EX = [
 { arquivo: 'scan_0041.pdf', tipo: 'livro', meta: { titulo: 'QUEIJO E OBRIGAÇÃO NATURAL', autor: 'Ulpiano Roedor' }, f: { autores: 'Ulpiano Roedor', titulo: 'Queijo e obrigação natural', subtitulo: 'ensaio sobre o adimplemento', edicao: '2', cidade: 'Rio de Janeiro', editora: 'Sótão', ano: '' },
   pag: [['Ulpiano Roedor'], ['Queijo e obrigação natural', 'g'], ['ensaio sobre o adimplemento', 'm'], ['2ª edição'], ['Sótão', 'z'], ['Rio de Janeiro'], ['1995']] },
 { arquivo: 'cap 3 (1).pdf', tipo: 'capitulo', meta: { titulo: 'Microsoft Word - cap3.doc', autor: 'user' }, f: { autores: 'Clara Bigodes; Miguel Toca', titulo: 'A posse do queijo', orgs: 'Marta Celeiro', livro: 'Direito das coisas miúdas', cidade: 'São Paulo', editora: 'Migalha', ano: '2003', paginas: '45-71' },
   pag: [['A posse do queijo', 'g'], ['Clara Bigodes e Miguel Toca'], ['1. O possuidor roedor. Quem encontra o queijo sem dono visível exerce sobre ele poder de fato, ainda que por poucos minutos.', 'e'], ['In: Marta Celeiro (org.), Direito das coisas miúdas. São Paulo: Migalha, 2003', 'z e'], ['45']] },
 { arquivo: 'FARELO, Inês. Nexo causal e ratoeiras, 1997.pdf', tipo: 'artigo', meta: {}, f: { autores: 'Inês Farelo', titulo: 'Nexo causal e ratoeiras', revista: 'Revista de Direito dos Sótãos', cidade: 'Curitiba', volume: '12', numero: '3', paginas: '88-109', periodo: 'jul./set.', ano: '1997' },
   pag: [['Revista de Direito dos Sótãos, v. 12, n. 3', 'e'], ['Nexo causal e ratoeiras', 'g'], ['Inês Farelo'], ['Resumo: examina-se a cadeia causal entre o queijo, a mola e o dano.', 'e'], ['Curitiba, jul./set. 1997, p. 88-109', 'z']] },
 { arquivo: 'tese_deposito_FINAL.pdf', tipo: 'tese', meta: { titulo: 'O fato do gato', autor: 'Miguel Toca' }, f: { autores: 'Miguel Toca', titulo: '', subtitulo: 'responsabilidade pela guarda de animais', trabalho: 'Tese', programa: 'Direito', faculdade: 'Faculdade de Direito', instituicao: 'Universidade do Porão', cidade: 'Niterói', ano: '2021' },
   pag: [['Universidade do Porão'], ['Faculdade de Direito'], ['Miguel Toca', 'm'], ['O fato do gato', 'g'], ['responsabilidade pela guarda de animais', 'm'], ['Tese de doutorado', 'z'], ['Niterói'], ['2021']] },
 { arquivo: 'L10406compilada.pdf', tipo: 'legislacao', meta: {}, f: { jurisdicao: 'Brasil', norma: 'Lei n. 10.406', data: '10 de janeiro de 2002', apelido: 'Código Civil', publicacao: 'Diário Oficial da União, 11 jan. 2002' },
   pag: [['Presidência da República'], ['Lei n. 10.406, de 10 de janeiro de 2002', 'g'], ['Institui o Código Civil.', 'm']] },
 { arquivo: 'acordao.pdf', tipo: 'jurisprudencia', meta: {}, f: { jurisdicao: 'Brasil', tribunal: 'Superior Tribunal de Justiça', orgao: '3. Turma', caso: 'REsp n. 0.000.000/RJ', tema: 'Ratoeira defeituosa', relator: 'Min. Fulano de Tal', data: '15 mar. 2026' },
   pag: [['Superior Tribunal de Justiça'], ['Recurso Especial n. 0.000.000/RJ', 'g'], ['Relator: Min. Fulano de Tal'], ['Ratoeira defeituosa. Dever de informar. Acórdão inventado para este protótipo.', 'e']] },
 { arquivo: 'Contestação final FINAL v3.pdf', tipo: 'peca', meta: {}, f: { especie: 'Contestação', partes: 'Roedor x Celeiro Ltda.', processo: '0000000-00.0000.0.00.0000', data: '15 mar. 2026' },
   pag: [['Excelentíssimo Juízo da Vara Cível', 'e'], ['Processo 0000000-00.0000.0.00.0000', 'e'], ['Contestação', 'g'], ['Celeiro Ltda., nos autos da ação movida por Ulpiano Roedor, apresenta a sua defesa.', 'e'], ['15 de março de 2026', 'z']] }
];
const novo = () => ({ aba: 'renomear', modelo: 'medio', sel: 0, hist: [], temp: 2, sis: 'mac', perfis: [], dica: 0,
  arqs: EX.map(e => ({ arquivo: e.arquivo, tipo: e.tipo, meta: e.meta, f: { ...e.f }, pag: e.pag, feito: '' })),
  aj: { mascote: 'rato', limiteNome: 180, maxAutores: 3, compostos: ABNT.PADRAO.compostos.join('\n'), pasta: '~/Library/CloudStorage/OneDrive-Pessoal/Biblioteca/Direito Civil' },
  ocr: { l: ['por'], pct: 0, feitos: [] }, comp: { nivel: 'media', teto: 5, uni: true, dpi: 300, cor: 'cinza', feitos: [] } });
let S = novo(), relogio = 0;
const op = () => ({ limiteNome: S.aj.limiteNome, maxAutores: S.aj.maxAutores, compostos: S.aj.compostos.split('\n').map(s => s.trim()).filter(Boolean) });
const calc = a => ABNT.nomear(a.tipo, S.modelo, a.f, op(), S.aj.pasta);

/* ---------- Assistente ---------- */
const DICAS = {
  renomear: ['Escolha um arquivo na lista e complete a ficha. O nome vai se formando lá embaixo.', 'Selecione um trecho da página com o mouse: eu levo o texto para o campo que você indicar.', 'Dois-pontos o OneDrive recusa. Eu troco por hífen e sigo a vida.'],
  ocr: ['Transformo página fotografada em texto que se pode buscar e copiar.', 'O PDF assinado digitalmente eu não toco. Mexer nele invalidaria a assinatura.', 'Livro antigo em francês? Marque também “Francês antigo”.'],
  compactar: ['Quanto mais eu mordo, mais leve fica o arquivo. E menos nítida a imagem.', 'Diga o teto em MB e eu procuro a melhor qualidade que cabe nele.', 'Páginas de scanners diferentes? Deixo todas no mesmo DPI.'],
  info: ['Rato educado não deixa migalha. Aqui está tudo o que eu guardo, e como apagar.'],
  ajustes: ['Se eu incomodar, chame o disquete. Ou escolha “Nenhum”, sem ressentimento.']
};
const fala = (t, pula) => { $('fala').textContent = t; if (pula) { $('boneco').classList.remove('pula'); void $('boneco').offsetWidth; $('boneco').classList.add('pula'); } };
$('boneco').onclick = () => { const d = DICAS[S.aba]; S.dica = (S.dica + 1) % d.length; fala(d[S.dica], true); };
function mascote() {
  const m = MASC[S.aj.mascote][1]; $('cena').style.display = m ? '' : 'none';
  if (m) $('boneco').innerHTML = pinta(m); $('icone').innerHTML = pinta(m || DISCO); $('roedor').innerHTML = pinta(m === DISCO ? DISCO : RATO);
  $('mascotes').innerHTML = Object.entries(MASC).map(([k, [n, d]]) => `<button type="button" data-m="${k}" aria-pressed="${k === S.aj.mascote}"><span>${d ? pinta(d) : ''}</span>${n}</button>`).join('');
}
$('mascotes').onclick = e => { const b = e.target.closest('[data-m]'); if (!b) return; S.aj.mascote = b.dataset.m; mascote(); $('mascotes').querySelector(`[data-m=${b.dataset.m}]`).focus(); fala(S.aj.mascote === 'disco' ? 'Um vírgula quarenta e quatro megabytes de pura disposição. Em que ajudo?' : 'Voltei! Guardaram queijo?', true); };

/* ---------- Abas ---------- */
const ABAS = ['renomear', 'ocr', 'compactar', 'info', 'ajustes'];
function abrir(a, foco) {
  S.aba = ABAS.includes(a) ? a : 'renomear'; S.dica = 0;
  for (const k of ABAS) { const t = $('t-' + k), on = k === S.aba; t.setAttribute('aria-selected', on); t.tabIndex = on ? 0 : -1; $(k).hidden = !on; if (on && foco) t.focus(); }
  fala(DICAS[S.aba][0]); if (S.aba === 'compactar') comp();
}
$('abas').onclick = e => { const b = e.target.closest('[role=tab]'); if (b) { abrir(b.id.slice(2)); history.replaceState(null, '', '#' + S.aba); } };
$('abas').onkeydown = e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { e.preventDefault(); abrir(ABAS[(ABAS.indexOf(S.aba) + d + ABAS.length) % ABAS.length], true); } };
addEventListener('hashchange', () => abrir(location.hash.slice(1)));
/* Controles da janela. Fora do app (página aberta no navegador), não existe janela para controlar. */
const janela = window.__TAURI__?.window.getCurrentWindow();
if (janela) { $('minimizar').onclick = () => janela.minimize(); $('maximizar').onclick = () => janela.toggleMaximize(); $('fechar').onclick = () => janela.close(); }

/* ---------- Renomear ---------- */
const situacao = a => { if (a.feito) return 'Renomeado'; const r = calc(a); return r.faltam.length ? 'Falta ' + r.faltam.join(', ') : r.cortes.length ? 'Pronto, com cortes' : 'Pronto'; };
function filas() {
  $('modelos').innerHTML = Object.entries(ABNT.MODELOS).map(([k, n]) => `<button type="button" data-mod="${k}" aria-pressed="${k === S.modelo}">${n}</button>`).join('');
  $('filas').tBodies[0].innerHTML = S.arqs.map((a, i) => `<tr class="${i === S.sel ? 'sel' : ''}"><td><button type="button" data-i="${i}" ${i === S.sel ? 'aria-current="true"' : ''}>${esc(a.feito || a.arquivo)}</button></td><td class="some">${ABNT.TIPOS[a.tipo].nome}</td><td>${esc(situacao(a))}</td></tr>`).join('');
}
function ficha() {
  const a = S.arqs[S.sel], t = ABNT.TIPOS[a.tipo];
  $('pag').innerHTML = a.pag.length ? a.pag.map(([x, c]) => `<p class="${c || ''}">${esc(x)}</p>`).join('') : '<p class="g">Prévia na etapa 2</p><p class="m">Aqui aparece a página do seu PDF.</p>';
  $('levar').textContent = 'Selecione um trecho da página para levá-lo a um campo.';
  const op1 = Object.entries(ABNT.TIPOS).map(([k, v]) => `<option value="${k}" ${k === a.tipo ? 'selected' : ''}>${v.nome}</option>`).join('');
  const HINT = { autores: 'Separe por ponto e vírgula', orgs: 'Separe por ponto e vírgula', paginas: '45-71', periodo: 'jul./set.', data: '15 mar. 2026' };
  $('grade').innerHTML = `<tr><th><label for="tipo">Tipo</label></th><td><select id="tipo">${op1}</select></td></tr>` + t.campos.map(([k, n]) =>
    `<tr data-l="${k}"><th><label for="c-${k}">${n}</label></th><td>${k === 'trabalho' ? `<select id="c-trabalho" data-k="trabalho">${['', 'Tese', 'Dissertação', 'TCC'].map(o => `<option ${o === (a.f[k] || '') ? 'selected' : ''}>${o}</option>`).join('')}</select>` : `<input type="text" id="c-${k}" data-k="${k}" autocomplete="off" spellcheck="false" placeholder="${HINT[k] || ''}" value="${esc(a.f[k] || '')}">`}</td></tr>`).join('');
  saida();
}
function sugestoes() {
  const a = S.arqs[S.sel], l = ABNT.sugerir(a.arquivo, a.meta).filter(s => ABNT.TIPOS[a.tipo].campos.some(c => c[0] === s.campo) && (a.f[s.campo] || '') !== s.valor);
  $('sug').hidden = !l.length || !!a.feito;
  $('sug').innerHTML = '<b>Sugestões para conferir</b><br>' + l.map((s, i) => `<button type="button" data-s="${i}">${esc(ABNT.TIPOS[a.tipo].campos.find(c => c[0] === s.campo)[1])}: ${esc(s.valor)} <small>(${s.origem})</small></button>`).join('');
  $('sug').onclick = e => { const b = e.target.closest('[data-s]'); if (b) { const s = l[b.dataset.s]; a.f[s.campo] = s.valor; ficha(); filas(); fala('Conferi o campo “' + ABNT.TIPOS[a.tipo].campos.find(c => c[0] === s.campo)[1].toLowerCase() + '”? Quem confere é você.', true); } };
}
function saida() {
  const a = S.arqs[S.sel], r = calc(a), m = r.medida, base = r.nome.slice(0, -4);
  const outros = S.arqs.filter((x, i) => i !== S.sel).map(x => x.feito || x.arquivo), unico = ABNT.semConflito(r.nome, outros);
  $('nome').textContent = a.feito || (base ? unico : 'Preencha a ficha para ver o nome');
  const metro = (n, v, max) => `<div class="metro">${n}: <b>${v}</b> de ${max}<div class="trilho fundo ${v > max ? 'cheio' : ''}"><i data-w="${Math.min(100, v / max * 100)}"></i></div></div>`;
  $('metros').innerHTML = metro('Nome', m.nome, S.aj.limiteNome) + metro('Caminho no Windows', m.windows, 260) + metro('Caminho no OneDrive', m.nuvem, 400);
  for (const i of $('metros').querySelectorAll('[data-w]')) i.style.width = i.dataset.w + '%';
  $('porque').textContent = a.feito ? 'Antes: ' + a.arquivo : r.faltam.length ? 'Falta preencher: ' + r.faltam.join(', ') + '.' : r.cortes.length ? 'Para caber no limite, o app tirou: ' + r.cortes.join(', ') + '.' : unico !== r.nome ? 'Já existe um arquivo com esse nome, por isso o “(2)”.' : 'Cabe em todos os limites, sem caracteres proibidos.';
  for (const tr of $('grade').querySelectorAll('[data-l]')) tr.classList.toggle('falta', ABNT.TIPOS[a.tipo].obrigatorios.includes(tr.dataset.l) && !(a.f[tr.dataset.l] || '').trim());
  $('aplicar').disabled = !r.pronto || !!a.feito; $('desfazer').disabled = !S.hist.length; a.unico = unico; sugestoes();
}
$('modelos').onclick = e => { const b = e.target.closest('[data-mod]'); if (b) { S.modelo = b.dataset.mod; filas(); saida(); $('modelos').querySelector(`[data-mod=${S.modelo}]`).focus(); } };
$('filas').onclick = e => { const b = e.target.closest('[data-i]') || e.target.closest('tr')?.querySelector('[data-i]'); if (b) { S.sel = +b.dataset.i; const y = $('filas').parentNode.scrollTop; filas(); ficha(); $('filas').parentNode.scrollTop = y; $('filas').querySelector(`[data-i="${S.sel}"]`).focus({ preventScroll: true }); } };
$('grade').addEventListener('input', e => { const k = e.target.dataset.k; if (!k) return; S.arqs[S.sel].f[k] = e.target.value; S.arqs[S.sel].feito && (S.arqs[S.sel].feito = ''); saida(); filas(); });
$('grade').addEventListener('change', e => { if (e.target.id === 'tipo') { S.arqs[S.sel].tipo = e.target.value; ficha(); filas(); $('tipo').focus(); } });
$('aplicar').onclick = () => { const a = S.arqs[S.sel]; a.feito = a.unico; S.hist.push(S.sel); $('stMsg').textContent = 'Renomeado: ' + a.arquivo;
  const prox = S.arqs.findIndex((x, i) => i > S.sel && !x.feito), resta = S.arqs.filter(x => !x.feito).length; if (prox >= 0) S.sel = prox; filas(); ficha();
  fala(resta ? 'Feito. ' + (resta === 1 ? 'Falta um.' : 'Faltam ' + resta + '.') + ' Se errou, é só desfazer.' : 'Estante arrumada! Nenhum “FINAL v3” à vista.', true); };
$('desfazer').onclick = () => { const i = S.hist.pop(); if (i == null) return; S.arqs[i].feito = ''; S.sel = i; filas(); ficha(); $('stMsg').textContent = 'Nome anterior de volta: ' + S.arqs[i].arquivo; fala('Nome antigo de volta. Ninguém viu nada.', true); };
$('copiar').onclick = () => navigator.clipboard?.writeText($('nome').textContent).then(() => $('stMsg').textContent = 'Nome copiado', () => $('stMsg').textContent = 'O sistema não deixou copiar');
$('juntarArq').onclick = () => { S.arqs.push({ arquivo: `scan_00${42 + S.arqs.length}.pdf`, tipo: 'livro', meta: {}, f: {}, pag: [], feito: '' }); S.sel = S.arqs.length - 1; filas(); ficha(); $('filas').parentNode.scrollTop = 1e5; fala('Na etapa 2, você vai arrastar os arquivos ou a pasta inteira. Por enquanto entrou uma ficha em branco.', true); };
document.addEventListener('selectionchange', () => {
  const s = getSelection(), t = s.toString().replace(/\s+/g, ' ').trim(); if (S.aba !== 'renomear' || !t || !$('pag').contains(s.anchorNode)) return;
  const a = S.arqs[S.sel]; $('levar').innerHTML = `Levar “${esc(t.length > 60 ? t.slice(0, 60) + '…' : t)}” para:<br>` + ABNT.TIPOS[a.tipo].campos.filter(c => c[0] !== 'trabalho').map(([k, n]) => `<button type="button" data-p="${k}">${n}</button>`).join(''); $('levar').dataset.t = t;
});
$('levar').onmousedown = e => e.preventDefault();
$('levar').onclick = e => { const b = e.target.closest('[data-p]'); if (!b) return; const a = S.arqs[S.sel], k = b.dataset.p; a.f[k] = $('levar').dataset.t; a.feito = ''; ficha(); filas(); fala('Levei para “' + b.textContent.toLowerCase() + '”.', true); };

/* ---------- OCR (encenado) ---------- */
const IDI = [['por', 'Português'], ['fra', 'Francês'], ['eng', 'Inglês'], ['spa', 'Espanhol'], ['ita', 'Italiano'], ['lat', 'Latim'], ['deu', 'Alemão'], ['frm', 'Francês antigo'], ['grc', 'Grego antigo'], ['ell', 'Grego moderno']];
const FO = [['scan_0041.pdf', 212, 'Só imagem'], ['cap 3 (1).pdf', 27, 'Só imagem'], ['acordao.pdf', 18, 'Texto em 4 páginas'], ['procuracao_assinada.pdf', 2, 'Assinado: fica de fora']];
function ocr() {
  $('ocrFila').innerHTML = FO.map(l => `<tr>${l.map(c => `<td>${esc(c)}</td>`).join('')}</tr>`).join('');
  $('idiomas').innerHTML = IDI.map(([k, n]) => `<label class="op"><input type="checkbox" id="l-${k}" ${S.ocr.l.includes(k) ? 'checked' : ''}><span>${n}</span></label>`).join('');
  $('ocrFeitos').innerHTML = S.ocr.feitos.map(f => `<li>${esc(f)}</li>`).join('');
}
$('idiomas').onchange = () => { S.ocr.l = IDI.map(i => i[0]).filter(k => $('l-' + k).checked); $('ocrIr').disabled = !S.ocr.l.length; };
const temp = n => { S.temp = n; $('stTemp').textContent = n ? n + ' temporários' : 'Sem temporários'; $('tempN').textContent = n ? `${n} arquivos, ${num(n * 3.2)} MB` : 'Pasta vazia'; $('esvaziar').disabled = !n; };
$('ocrIr').onclick = () => {
  const lista = FO.slice(0, 3), tot = lista.reduce((s, l) => s + l[1], 0); let p = 0; S.ocr.feitos = []; ocr(); $('ocrIr').disabled = true; clearInterval(relogio); fala('Lendo… óculos postos, silêncio na sala.', true);
  relogio = setInterval(() => { p = Math.min(tot, p + 7); let r = p, i = 0; while (i < lista.length && r >= lista[i][1]) { r -= lista[i][1]; i++; }
    if (i > S.ocr.feitos.length) { S.ocr.feitos = lista.slice(0, i).map(l => 'Pronto: ' + l[0].replace('.pdf', ' (OCR).pdf')); ocr(); $('ocrIr').disabled = true; }
    $('ocrProg').firstChild.style.width = p / tot * 100 + '%'; $('ocrProg').setAttribute('aria-valuenow', Math.round(p / tot * 100)); temp(p < tot ? 3 : 0);
    $('ocrTxt').textContent = p < tot ? `Página ${r + 1} de ${lista[i][1]} em ${lista[i][0]}` : 'Terminado. Os originais continuam no lugar e a pasta temporária está vazia.';
    if (p >= tot) { clearInterval(relogio); $('ocrIr').disabled = false; fala('Li tudo. Agora dá para buscar palavras dentro do PDF.', true); } }, 70);
};

/* ---------- Compactar (estimativa encenada) ---------- */
const FC = [['processo_integral.pdf', 38.4], ['scan_0041.pdf', 22.1], ['documentos_autor.pdf', 9.6]];
const NIV = { leve: ['Leve', 'Quase sem perda', .72], media: ['Recomendada', 'Boa para ler na tela e protocolar', .4], extrema: ['Extrema', 'Menor arquivo, imagem mais pobre', .2] };
const fator = c => (({ cor: 1, cinza: .82, pb: .3 })[c.cor]) * (c.uni ? Math.pow(c.dpi / 300, 1.3) : 1);
const depois = (mb, c) => { const f = fator(c); if (c.nivel !== 'teto') return [Math.min(mb * .97, mb * NIV[c.nivel][2] * f), true]; const min = mb * .1 * Math.min(1, f), livre = mb * .72 * f; return livre <= c.teto ? [livre, true] : min <= c.teto ? [c.teto * .96, true] : [min, false]; };
function comp() {
  const c = S.comp; if (!$('niveis').innerHTML) $('niveis').innerHTML = Object.entries(NIV).map(([k, v]) => `<label class="op"><input type="radio" name="nivel" value="${k}"><span>${v[0]}<small>${v[1]}</small></span></label>`).join('');
  document.querySelector(`[name=nivel][value=${c.nivel}]`).checked = true; $('teto').value = c.teto; $('uniforme').checked = c.uni; $('dpi').value = c.dpi; $('cor').value = c.cor; $('dpi').disabled = !c.uni;
  const r = FC.map(([n, mb]) => [n, mb, ...depois(mb, c)]), a = r.reduce((s, x) => s + x[1], 0), d = r.reduce((s, x) => s + x[2], 0), ruim = r.filter(x => !x[3]);
  $('mbAntes').textContent = num(a) + ' MB'; $('mbDepois').textContent = num(d) + ' MB';
  $('compFila').innerHTML = r.map(x => `<tr><td>${esc(x[0])}</td><td>${num(x[1])} MB</td><td>${num(x[2])} MB${x[3] ? '' : ', não coube'}</td></tr>`).join('');
  const w = $('queijo').clientWidth || 500, larg = Math.max(26, (w - 110) * d / a); $('peca').innerHTML = QUEIJO + MORDIDA; $('peca').style.width = larg + 'px'; $('roedor').style.left = larg + 14 + 'px';
  $('compTxt').textContent = ruim.length ? `${ruim[0][0]} não cabe em ${num(c.teto)} MB com essas opções. Tente preto e branco ou um DPI menor.` : `Corta ${Math.round((1 - d / a) * 100)}% do tamanho.` + (c.uni ? ` Todas as páginas saem em ${c.dpi} dpi.` : ' Cada página mantém o DPI de origem.');
  $('perfil').innerHTML = '<option value="">Escolher perfil</option>' + S.perfis.map((p, i) => `<option value="${i}" ${JSON.stringify(p.c) === JSON.stringify({ nivel: c.nivel, teto: c.teto, uni: c.uni, dpi: c.dpi, cor: c.cor }) ? 'selected' : ''}>${esc(p.n)}</option>`).join('');
  $('compFeitos').innerHTML = c.feitos.map(f => `<li>${esc(f)}</li>`).join('');
}
$('compactar').addEventListener('input', e => { const c = S.comp, t = e.target; if (t.name === 'nivel') c.nivel = t.value; else if (t.id === 'teto') { c.teto = Math.max(.5, +t.value || .5); c.nivel = 'teto'; } else if (t.id === 'uniforme') c.uni = t.checked; else if (t.id === 'dpi') c.dpi = +t.value; else if (t.id === 'cor') c.cor = t.value; else if (t.id === 'perfil') { if (t.value !== '') Object.assign(c, S.perfis[t.value].c); } else return; const v = $('teto').value; comp(); if (t.id === 'teto') $('teto').value = v; });
$('salvarPerfil').onclick = () => { const c = S.comp, n = (c.nivel === 'teto' ? `Até ${num(c.teto)} MB` : NIV[c.nivel][0]) + (c.uni ? `, ${c.dpi} dpi` : '') + ', ' + $('cor').selectedOptions[0].text.toLowerCase(); if (!S.perfis.some(p => p.n === n)) S.perfis.push({ n, c: { nivel: c.nivel, teto: c.teto, uni: c.uni, dpi: c.dpi, cor: c.cor } }); comp(); $('perfil').value = S.perfis.findIndex(p => p.n === n); $('stMsg').textContent = 'Perfil salvo: ' + n; fala('Guardei: ' + n + '. Na etapa 4, você vai poder dar o nome do tribunal.', true); };
$('compIr').onclick = () => { const r = FC.map(([n, mb]) => [n.replace('.pdf', ' (compactado).pdf'), ...depois(mb, S.comp)]), k = r.filter(x => x[2]).length; S.comp.feitos = r.map(x => x[2] ? `Pronto: ${x[0]}, ${num(x[1])} MB` : `Não coube: ${x[0]} ficou com ${num(x[1])} MB`); comp(); fala(k === r.length ? 'Nhac! Os originais continuam ao lado, inteiros.' : 'Mordi o que pude. Um deles passou do teto: tente preto e branco ou um DPI menor.', true); $('stMsg').textContent = `${k} de ${r.length} dentro do pedido`; };

/* ---------- Info ---------- */
const LUG = { mac: ['macOS', '~/Rato de Biblioteca/', [['Temporários', 'Imagens das páginas durante o OCR e a compactação', 'Sim, com o app fechado'], ['ajustes.json', 'Suas preferências e perfis de protocolo', 'Sim. O app volta ao padrão'], ['historico.json', 'Nomes antigos, para o botão Desfazer', 'Sim. Só se perde o desfazer']], '~/Library/WebKit e ~/Library/Caches', ['Feche o app.', 'No Finder, abra a sua pasta pessoal (Shift + Command + H).', 'Arraste “Rato de Biblioteca” para a Lixeira e esvazie a Lixeira.', 'Para remover o app também, arraste-o da pasta Aplicativos para a Lixeira.']],
  win: ['Windows', 'C:\\Users\\você\\Rato de Biblioteca\\', null, '%LOCALAPPDATA%', ['Feche o app.', 'No Explorador de Arquivos, abra C:\\Users e a pasta com o seu nome.', 'Apague “Rato de Biblioteca” e esvazie a Lixeira.', 'Para remover o app também, use Configurações, Aplicativos.']] };
function info() {
  const L = LUG[S.sis], its = LUG.mac[2]; $('tempP').textContent = L[1] + 'Temporários';
  $('sistemas').innerHTML = Object.entries(LUG).map(([k, v]) => `<button type="button" data-sis="${k}" aria-pressed="${k === S.sis}">${v[0]}</button>`).join('');
  $('lugares').innerHTML = its.map(i => `<tr><td><code>${esc(L[1] + i[0])}</code></td><td>${i[1]}</td><td>${i[2]}</td></tr>`).join('') + `<tr><td><code>${L[3]}</code></td><td>Restos que o sistema cria para a janela do app, se houver</td><td>Sim, com o app fechado</td></tr>`;
  $('passos').innerHTML = L[4].map(p => `<li>${p}</li>`).join('');
}
$('sistemas').onclick = e => { const b = e.target.closest('[data-sis]'); if (b) { S.sis = b.dataset.sis; info(); } };
$('esvaziar').onclick = () => { temp(0); fala('Nem uma migalha.', true); $('stMsg').textContent = 'Pasta temporária vazia'; };
$('abrirPasta').onclick = () => fala('Na etapa 5, este botão vai abrir a pasta no Finder ou no Explorador.', true);

/* ---------- Ajustes ---------- */
function ajustes() { for (const k of ['pasta', 'limiteNome', 'maxAutores', 'compostos']) $(k).value = S.aj[k]; }
$('ajustes').addEventListener('input', e => { const k = e.target.id; if (!(k in S.aj)) return; S.aj[k] = e.target.type === 'number' ? Math.min(+e.target.max, Math.max(+e.target.min, +e.target.value || +e.target.min)) : e.target.value; filas(); saida(); });

function tudo() { mascote(); filas(); ficha(); ocr(); comp(); info(); ajustes(); temp(S.temp); abrir(location.hash.slice(1) || S.aba); }
new ResizeObserver(() => { if (S.aba === 'compactar') comp(); }).observe($('painel'));
tudo();
}
