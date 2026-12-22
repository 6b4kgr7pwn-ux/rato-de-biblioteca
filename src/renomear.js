/* A aba Renomear: a lista, a ficha, o nome que se forma e o desfazer. As regras do nome estão em abnt.js. */
import { $, aj, avisa, esc, fala, pergunta, plural } from './comum.js';
import { chama } from './ponte.js';
import { COMUNS, EXEMPLO, LARGURA, levar } from './campos.js';
import { MASCOTES } from './mascotes.js';
import * as pagina from './pagina.js';

const { TIPOS, MODELOS } = ABNT;
let arqs = [], sel = -1, feitos = [], ocupado = false;
const atual = () => arqs[sel], voz = () => MASCOTES[aj.mascote];
const opcoes = () => ({ limiteNome: aj.limiteNome, maxAutores: aj.maxAutores, compostos: aj.compostos.split('\n').map(s => s.trim()).filter(Boolean) });
const calc = a => { const r = ABNT.nomear(a.tipo, aj.modelo, a.f, opcoes(), a.pasta); r.vazio = !TIPOS[a.tipo].campos.some(([k]) => (a.f[k] || '').trim()); r.livre = ABNT.semConflito(r.nome, a.vizinhos); return r; };
const rotulo = (a, k) => TIPOS[a.tipo].campos.find(c => c[0] === k)[1];
const lista = l => l.length < 2 ? l.join('') : l.slice(0, -1).join(', ') + ' e ' + l.at(-1);
const TIRAR = '<svg viewBox="0 0 8 8" aria-hidden="true"><path d="M0 0h2l2 2 2-2h2v2L6 4l2 2v2H6L4 6 2 8H0V6l2-2-2-2z"/></svg>';

/* ---------- Chegada dos arquivos ---------- */
export async function receber(r) {
  for (const n of r.novos) arqs.push({ ...n, original: n.arquivo, tipo: 'livro', f: {}, pag: 1, hist: [], vizinhos: [], det: null });
  if (r.novos.length) { sel = arqs.findIndex(a => a.id === r.novos[0].id); desenha(); }
  if (r.em_subpastas) {
    const v = await pergunta('Incluir as subpastas?', `<p>Há mais ${plural(r.em_subpastas, 'PDF', 'PDFs')} em subpastas.</p>`, [['Não incluir', 'nao'], ['Incluir', 'sim', true]]);
    return receber(await chama('subpastas', { incluir: v === 'sim' }));
  }
  const fora = [];
  if (r.cheia) fora.push('a lista chegou ao máximo de 2.000 arquivos, e o resto ficou de fora');
  if (r.outros) fora.push(plural(r.outros, 'arquivo não é PDF e ficou de fora', 'arquivos não são PDF e ficaram de fora'));
  if (r.repetidos) fora.push(plural(r.repetidos, 'já estava na lista', 'já estavam na lista'));
  if (fora.length) avisa('Nem tudo entrou', lista(fora).replace(/^./, c => c.toUpperCase()) + '.');
}
async function escolher(pasta) { try { await receber(await chama('escolher', { pasta })); } catch (e) { avisa('Não deu certo', e.texto); } }
$('escolher').onclick = $('juntar').onclick = () => escolher(false);
$('escolherPasta').onclick = () => escolher(true);

/* ---------- Lista ---------- */
function situacao(a, r = calc(a)) {
  if (a.hist.length && r.livre === a.arquivo) return ['Renomeado', true];
  if (r.vazio) return ['A preencher'];
  if (!r.pronto) return ['Não cabe'];
  return [r.cortes.length ? 'Pronto, com cortes' : r.faltam.length === 1 ? `Pronto, sem ${r.faltam[0]}` : 'Pronto', true];
}
function linha(a, i) {
  const [t, bom] = situacao(a), li = document.createElement('li');
  li.className = (i === sel ? 'sel ' : '') + (bom ? 'pronto' : '');
  li.innerHTML = `<button type="button" class="escolhe" data-i="${i}" ${i === sel ? 'aria-current="true"' : ''} title="${esc(a.arquivo)}"><span>${esc(a.arquivo)}</span><small>${t}</small></button>` + (i === sel ? `<button type="button" class="tirar" aria-label="Tirar da lista. O arquivo continua no computador" title="Tirar da lista. O arquivo continua no computador">${TIRAR}</button>` : '');
  return li;
}
function desenhaLista() { $('filas').replaceChildren(...arqs.map(linha)); $('filas').children[sel]?.scrollIntoView({ block: 'nearest' }); }
$('filas').onclick = async e => {
  if (e.target.closest('.tirar')) {
    const [a] = arqs.splice(sel, 1); chama('tirar', { id: a.id }); feitos = feitos.filter(x => x.arq !== a);
    sel = Math.min(sel, arqs.length - 1); desenha(); return;
  }
  const b = e.target.closest('[data-i]'); if (b) { escolhe(+b.dataset.i); $('filas').children[sel].firstChild.focus({ preventScroll: true }); }
};
$('filas').onkeydown = e => { const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d && arqs[sel + d]) { e.preventDefault(); escolhe(sel + d); $('filas').children[sel].firstChild.focus(); } };
function escolhe(i) { if (i !== sel) { sel = i; desenha(); } }

/** Refaz a tela inteira para o arquivo escolhido. */
export function desenha() {
  const a = atual(); $('vazio').hidden = !!a; $('trabalho').hidden = !a;
  if (!a) { fala(voz().ola || ''); return; }
  desenhaLista(); desenhaFicha(); vizinhanca(a); pagina.mostra(a);
}
async function vizinhanca(a) { try { a.vizinhos = await chama('vizinhos', { id: a.id }); if (a === atual()) atualiza(); } catch { /* a explicação aparece na hora de renomear */ } }

/* ---------- Ficha ---------- */
$('tipo').innerHTML = Object.entries(TIPOS).map(([k, t]) => `<option value="${k}">${t.nome}</option>`).join('');
function desenhaFicha() {
  const a = atual(); $('tipo').value = a.tipo;
  $('grade').innerHTML = TIPOS[a.tipo].campos.map(([k, n]) => {
    const campo = k === 'trabalho'
      ? `<select id="c-${k}" data-k="${k}">${['', 'Tese', 'Dissertação', 'TCC'].map(o => `<option${o === (a.f[k] || '') ? ' selected' : ''}>${o}</option>`).join('')}</select>`
      : `<input type="text" id="c-${k}" data-k="${k}" spellcheck="false" autocomplete="off" value="${esc(a.f[k])}"><button type="button" class="usar" data-u="${k}" hidden>Usar</button><button type="button" class="liga outra" data-o="${k}" hidden></button>`;
    return `<div class="campo" data-l="${k}" data-c="${LARGURA[a.tipo][k] || 3}"><label for="c-${k}">${n}</label>${campo}</div>`;
  }).join('');
  atualiza(); dica();
}
/** Só sugere para campo vazio, e só preenche quando a pessoa clica. */
function sugestoes(a) {
  const m = {};
  const troca = a.tipo === 'outro' ? { titulo: 'descricao', autores: 'pessoa', ano: 'data' } : {};
  for (const s of ABNT.sugerir(a.original, a.det ? { titulo: a.det.titulo, autor: a.det.autor } : {}).map(s => ({ ...s, campo: troca[s.campo] || s.campo }))) if (TIPOS[a.tipo].campos.some(c => c[0] === s.campo) && !(a.f[s.campo] || '').trim()) (m[s.campo] ??= []).push(s);
  return m;
}
function atualiza() {
  const a = atual(), r = calc(a), m = r.medida, sug = sugestoes(a), n = Object.keys(sug).length, igual = r.livre === a.arquivo;
  for (const d of $('grade').children) {
    const k = d.dataset.l, [s, outra] = sug[k] || [], c = d.children[1];
    d.classList.toggle('sugere', !!s);
    if (c.tagName !== 'INPUT') continue;
    c.placeholder = s ? s.valor : EXEMPLO[k] || '';
    const [usar, mais] = d.querySelectorAll('button');
    usar.hidden = !s; if (s) { usar.title = `Sugestão tirada ${s.origem === 'metadados' ? 'dos metadados' : 'do nome'} do arquivo: ${s.valor}`; usar.setAttribute('aria-label', `Usar a sugestão ${s.valor} em ${rotulo(a, k)}`); }
    mais.hidden = !outra; if (outra) mais.textContent = 'ou: ' + outra.valor;
  }
  $('usarTodas').hidden = n < 2; $('usarTodas').textContent = `Usar as ${n} sugestões`;
  $('copiarFicha').hidden = arqs.length < 2 || !COMUNS.some(k => (a.f[k] || '').trim() && TIPOS[a.tipo].campos.some(c => c[0] === k));

  const nome = $('nome'); nome.classList.toggle('nada', r.vazio);
  nome.textContent = r.vazio ? 'O nome aparece aqui conforme você preenche a ficha.' : r.livre;
  $('modelos').innerHTML = Object.entries(MODELOS).map(([k, t]) => `<button type="button" data-mod="${k}" aria-pressed="${k === aj.modelo}">${t}</button>`).join('');
  const passou = [[m.nome, aj.limiteNome, 'o nome'], [m.windows, ABNT.PADRAO.limiteWindows, 'o caminho no Windows'], [m.nuvem, ABNT.PADRAO.limiteNuvem, 'o caminho no OneDrive'], [m.bytes, 255, 'o nome, em bytes,']].find(([v, max]) => v > max);
  const ultimo = a.hist.at(-1);
  let t = '', alerta = false;
  if (a.falha) { t = a.falha; alerta = true; }
  else if (ultimo && igual) t = 'Renomeado. Antes: ' + ultimo.antes;
  else if (r.vazio) t = '';
  else if (passou) { t = `Ainda não cabe: ${passou[2]} tem ${passou[0]} caracteres, e o limite é ${passou[1]}. Encurte o título ou mova o arquivo para uma pasta mais próxima da raiz.`; alerta = true; }
  else if (igual) t = 'O arquivo já tem esse nome.';
  else if (r.cortes.length) { t = `Para caber no limite, tirei: ${lista(r.cortes)}.`; alerta = true; }
  else if (r.livre !== r.nome) t = 'Já existe um arquivo com esse nome na pasta, por isso o número no fim.';
  else if (r.faltam.length) t = `Sem ${lista(r.faltam)}. Se você não souber, pode renomear assim mesmo.`;
  else t = `${m.nome} caracteres. Cabe no OneDrive e no Windows.`;
  $('porque').textContent = t; $('porque').classList.toggle('alerta', alerta);
  $('aplicar').disabled = ocupado || !r.pronto || igual; $('copiar').disabled = r.vazio;
  const volta = ultimo || feitos.at(-1)?.arq.hist.at(-1); $('desfazer').disabled = ocupado || !volta; $('desfazer').title = volta ? 'Volta para: ' + volta.antes : '';
  const li = $('filas').children[sel]; if (li) { const [s, bom] = situacao(a, r); li.classList.toggle('pronto', !!bom); li.querySelector('small').textContent = s; }
}
/** Muda a regra do nome (modelo, limites): vale para todos. */
export function recalcula() { if (atual()) { desenhaLista(); atualiza(); } }

function poe(valores) { const a = atual(); a.falha = ''; for (const [k, v] of Object.entries(valores)) { a.f[k] = v; const c = $('c-' + k); if (c) c.value = v; } atualiza(); }
$('grade').addEventListener('input', e => { const k = e.target.dataset.k; if (k) { atual().f[k] = e.target.value; atual().falha = ''; atualiza(); } });
$('grade').addEventListener('click', e => {
  const u = e.target.closest('[data-u],[data-o]'); if (!u) return;
  const k = u.dataset.u || u.dataset.o; poe({ [k]: sugestoes(atual())[k][u.dataset.u ? 0 : 1].valor }); $('c-' + k).focus();
});
$('usarTodas').onclick = () => { poe(Object.fromEntries(Object.entries(sugestoes(atual())).map(([k, [s]]) => [k, s.valor]))); fala('Preenchi com as sugestões. Confira cada uma antes de renomear.', true); };
$('tipo').onchange = () => { atual().tipo = $('tipo').value; desenhaFicha(); $('tipo').focus(); };
/* Enter passa ao próximo campo; no último, vai para o botão. */
$('ficha').onsubmit = e => e.preventDefault();
$('ficha').onkeydown = e => { if (e.key !== 'Enter' || !e.target.dataset.k) return; e.preventDefault(); const c = [...$('grade').querySelectorAll('[data-k]')], p = c[c.indexOf(e.target) + 1]; (p || ($('aplicar').disabled ? c[0] : $('aplicar'))).focus(); };

/* A caixa "Todos" marca e desmarca as outras, e acompanha o que a pessoa faz nelas. */
$('dCorpo').addEventListener('change', e => {
  const todos = $('dCorpo').querySelector('[name=todos]'), cada = [...$('dCorpo').querySelectorAll('[name=p]')]; if (!todos) return;
  if (e.target === todos) for (const c of cada) c.checked = todos.checked; else todos.checked = cada.every(c => c.checked);
});
$('copiarFicha').onclick = async () => {
  const a = atual(), campos = TIPOS[a.tipo].campos.filter(([k]) => COMUNS.includes(k) && (a.f[k] || '').trim());
  const caixa = (nome, valor, texto, on) => `<label class="op"><input type="checkbox" name="${nome}" value="${valor}" ${on ? 'checked' : ''}><span>${esc(texto)}</span></label>`;
  const outros = arqs.filter(x => x !== a && !x.hist.length);
  if (!outros.length) return avisa('Nada para copiar', 'Os outros arquivos da lista já foram renomeados.');
  const v = await pergunta('Copiar para outras fichas', `<p>Só preenche o que estiver vazio.</p><b>O quê</b><div class="marcas">${caixa('q', 'tipo', 'Tipo: ' + TIPOS[a.tipo].nome, true)}${campos.map(([k, n]) => caixa('q', k, n + ': ' + a.f[k], k !== 'autores')).join('')}</div><b>Para quais arquivos</b><div>${outros.length > 1 ? caixa('todos', '', 'Todos', false) : ''}${outros.map(x => caixa('p', x.id, x.arquivo, outros.length === 1)).join('')}</div>`, [['Cancelar', ''], ['Copiar', 'sim', true]]);
  if (v !== 'sim') return;
  const marcados = n => [...$('dCorpo').querySelectorAll(`[name=${n}]:checked`)].map(c => c.value), que = marcados('q'), para = new Set(marcados('p').map(Number));
  if (!para.size || !que.length) return fala('Nada foi copiado: faltou marcar o quê ou para quais arquivos.', true);
  for (const x of arqs) if (para.has(x.id)) {
    if (que.includes('tipo') && !Object.values(x.f).some(Boolean)) x.tipo = a.tipo;
    for (const k of que) if (k !== 'tipo' && TIPOS[x.tipo].campos.some(c => c[0] === k) && !(x.f[k] || '').trim()) x.f[k] = a.f[k];
  }
  desenhaLista(); fala(`Copiei para ${plural(para.size, 'ficha', 'fichas')}.`, true);
};

/* ---------- O nome, o renomear e o desfazer ---------- */
$('modelos').onclick = e => { const b = e.target.closest('[data-mod]'); if (b) { aj.modelo = b.dataset.mod; document.dispatchEvent(new Event('ajustes')); recalcula(); $('modelos').querySelector(`[data-mod=${aj.modelo}]`).focus(); } };
$('copiar').onclick = () => navigator.clipboard?.writeText($('nome').textContent).then(() => fala('Nome copiado.', true), () => fala('O sistema não deixou copiar.'));

$('aplicar').onclick = async () => {
  const a = atual(); ocupado = true; a.falha = ''; atualiza();
  for (let vez = 1; ; vez++) {
    try {
      a.vizinhos = await chama('vizinhos', { id: a.id });
      const novo = calc(a).livre, e = await chama('renomear', { id: a.id, novo });
      a.hist.push({ entrada: e.id, antes: e.de }); a.arquivo = novo; feitos.push({ arq: a }); break;
    } catch (e) {
      if (e.codigo === 'existe' && vez < 3) continue; // outro programa ocupou o nome neste instante: tenta o próximo número
      a.falha = e.texto; ocupado = false; return a === atual() ? atualiza() : desenhaLista();
    }
  }
  ocupado = false;
  const falta = x => !x.hist.length, depois = arqs.findIndex((x, i) => i > sel && falta(x)), qualquer = depois >= 0 ? depois : arqs.findIndex(falta);
  if (qualquer >= 0) sel = qualquer;
  fala(qualquer >= 0 ? voz().feito || '' : voz().fim || '', true); calado = Date.now() + 5000; desenha();
  if (qualquer < 0) $('desfazer').focus();
};
$('desfazer').onclick = async () => {
  const a = atual()?.hist.length ? atual() : feitos.at(-1)?.arq, h = a?.hist.at(-1); if (!h) return;
  ocupado = true; atualiza();
  try { volta(await chama('desfazer', { entrada: h.entrada })); sel = arqs.indexOf(a); fala(voz().desfeito || '', true); calado = Date.now() + 5000; }
  catch (e) { a.falha = e.texto; if (e.codigo === 'ja') { a.hist.pop(); a.arquivo = h.antes; } }
  ocupado = false; desenha();
};
/** Acerta a lista depois que um nome antigo voltou. */
function volta(d) {
  const a = arqs.find(x => x.id === d.arquivo); if (!a) return;
  a.arquivo = d.de; a.falha = ''; a.hist = a.hist.filter(h => h.entrada !== d.id);
  const i = feitos.findLastIndex(x => x.arq === a); if (i >= 0) feitos.splice(i, 1);
}

/** Tudo o que foi renomeado, inclusive em outros dias. */
export async function antigas() {
  const l = await chama('historico');
  if (!l.length) return avisa('Renomeações anteriores', 'Nada para desfazer.');
  const quando = s => new Date(s * 1000).toLocaleString('pt-BR', { dateStyle: 'short', timeStyle: 'short' });
  const p = pergunta('Renomeações anteriores', `<ul class="antigas fundo">${l.map(e => `<li><p><b>${esc(e.para)}</b><br>Antes: ${esc(e.de)}<br><span class="menor">${quando(e.quando)}</span></p><button type="button" class="miudo" data-e="${e.id}">Desfazer</button></li>`).join('')}</ul>`, [['Fechar', 'ok', true]]);
  $('dCorpo').onclick = async e => {
    const b = e.target.closest('[data-e]'); if (!b) return;
    b.disabled = true; const li = b.closest('li');
    try { const d = await chama('desfazer', { entrada: +b.dataset.e }); volta(d); li.innerHTML = `<p>De volta: <b>${esc(d.de)}</b></p>`; }
    catch (x) { li.querySelector('p').insertAdjacentHTML('beforeend', `<br><b>${esc(x.texto)}</b>`); }
  };
  await p; $('dCorpo').onclick = null;
  $('verAntigas').hidden = !(await chama('historico')).length;
  if (atual()) desenha();
}
$('verAntigas').onclick = antigas;

/* ---------- Página e dicas ---------- */
pagina.prepara(
  (k, t) => { poe({ [k]: levar(k, atual().f[k], t) }); fala(`Levei para “${rotulo(atual(), k).toLowerCase()}”. Confira.`, true); },
  a => { if (a === atual()) { atualiza(); dica(); } },
  (a, tem) => { if (!tem && a === atual() && !Object.keys(sugestoes(a)).length && Date.now() > calado) fala('Esta página é só imagem. Digite os dados na ficha; clicar nela, só depois do OCR.'); }
);
/** A frase certa para o momento. Com `outra`, passa para a próxima. */
let ponto = 0, calado = 0;
export function dica(outra) {
  if (!outra && Date.now() < calado) return; // não apaga a frase que acabou de ser dita
  const a = atual(); if (!a) return fala(voz().ola || '', outra);
  const d = [];
  if (Object.keys(sugestoes(a)).length) d.push('Achei sugestões no próprio arquivo. Clique em “Usar” e confira.');
  d.push('Clique numa linha da página, e eu levo o texto para a ficha.', 'Para pegar só um pedaço da página, arraste o mouse por cima dele.', 'Nada é obrigatório. O que você não souber fica fora do nome.', 'Ano incerto? A ABNT aceita [ca. 1995] ou, só com a década, [199-].', 'Não é livro nem peça? Escolha “Outro documento” no tipo.', 'Enxuto, Médio ou Completo: escolha quanto entra no nome.');
  ponto = outra ? (ponto + 1) % d.length : 0; fala(d[ponto], outra);
}
