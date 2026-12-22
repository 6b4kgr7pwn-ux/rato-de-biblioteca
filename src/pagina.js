/* A página do PDF: desenho, avanço, ampliação e o texto, que se leva para a ficha com um clique. */
import { $, esc } from './comum.js';
import { chama } from './ponte.js';
import { limparTrecho } from './campos.js';

let arq = null, vez = 0, amplo = false, aoLevar, aoLer, aoVer;
/** `levar(campo, texto)`, `ler(arquivo)` depois dos metadados e `ver(arquivo, temTexto)` a cada página mostrada. */
export function prepara(levar, ler, ver) { aoLevar = levar; aoLer = ler; aoVer = ver; }

function recado(html) {
  $('recado').innerHTML = html; $('recado').hidden = !html; $('pag').hidden = !!html;
  if (html) { $('totalPag').textContent = ''; $('numPag').value = ''; }
  for (const b of ['voltaPag', 'vaiPag', 'numPag', 'ampliar']) $(b).disabled = !!html;
}

/** Mostra o arquivo escolhido. Lê os dados dele na primeira vez. */
export async function mostra(a) {
  arq = a; fechaLevar(); const v = ++vez;
  if (!a.det && a.nuvem && !a.baixar) {
    recado(`<p>Este arquivo está só na nuvem. Para mostrar a página, o sistema precisa baixá-lo (${(a.bytes / 1e6).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} MB).</p><button type="button" class="miudo" data-faz="baixar">Baixar e mostrar</button><p class="menor">Dá para renomear sem baixar.</p>`);
    return;
  }
  if (!a.det) {
    recado('<p>Abrindo…</p>');
    try { a.det = await chama('detalhes', { id: a.id }); a.nuvem = false; }
    catch (e) {
      if (v !== vez) return;
      if (e.codigo === 'senha') recado('<p>Este PDF tem senha.</p><input type="password" id="senha" aria-label="Senha do PDF"><button type="button" class="miudo" data-faz="senha">Abrir</button><p class="menor">A senha não é gravada. Dá para renomear sem abrir.</p>');
      else recado(`<p>${esc(e.texto)}</p>`);
      return;
    }
    aoLer(a);
    if (v !== vez) return;
  }
  recado(''); await desenha();
}

async function desenha() {
  const a = arq, v = ++vez, q = $('quadro'), pontos = window.devicePixelRatio || 1;
  $('numPag').value = a.pag; $('numPag').max = a.det.paginas; $('totalPag').textContent = 'de ' + a.det.paginas.toLocaleString('pt-BR');
  $('voltaPag').disabled = a.pag <= 1; $('vaiPag').disabled = a.pag >= a.det.paginas;
  try {
    const bruto = await chama('pagina', { id: a.id, numero: a.pag - 1, largura: Math.round((q.clientWidth - 14) * pontos), altura: amplo ? 0 : Math.round((q.clientHeight - 14) * pontos) });
    if (v !== vez) return;
    const b = new Uint8Array(bruto), n = new DataView(b.buffer, b.byteOffset), w = n.getUint32(0, true), h = n.getUint32(4, true), t = $('tela');
    t.width = w; t.height = h;
    t.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(b.buffer, b.byteOffset + 8, w * h * 4), w, h), 0, 0);
    $('pag').style.width = w / pontos + 'px'; $('pag').style.height = h / pontos + 'px';
    escreve([]);
    const achadas = await chama('texto', { id: a.id, numero: a.pag - 1 });
    if (v === vez) { escreve(achadas); aoVer(a, achadas.length > 0); }
  } catch (e) { if (v === vez) recado(`<p>${esc(e.texto)}</p>`); }
}

/* Uma caixa invisível sobre cada palavra. Ela só ganha cor quando o mouse passa ou escolhe. */
let palavras = [], caixas = [];
function escreve(achadas) {
  palavras = achadas;
  caixas = achadas.map(p => { const s = document.createElement('span'); s.textContent = p.t + ' '; for (const [k, v] of [['left', p.x], ['top', p.y], ['width', p.w], ['height', p.h]]) s.style[k] = v * 100 + '%'; return s; });
  $('texto').replaceChildren(...caixas); $('texto').classList.toggle('tem', caixas.length > 0);
}

function vai(n) { if (!arq?.det) return; const p = Math.min(arq.det.paginas, Math.max(1, Math.round(n) || 1)); if (p === arq.pag) { $('numPag').value = p; return; } arq.pag = p; fechaLevar(); $('quadro').scrollTop = 0; desenha(); }
$('voltaPag').onclick = () => vai(arq.pag - 1);
$('vaiPag').onclick = () => vai(arq.pag + 1);
$('numPag').onchange = () => vai(+$('numPag').value);
$('ampliar').onclick = () => { amplo = !amplo; $('trabalho').classList.toggle('amplo', amplo); $('ampliar').setAttribute('aria-pressed', amplo); $('ampliar').textContent = amplo ? 'Reduzir' : 'Ampliar'; };
$('recado').onclick = async e => {
  const f = e.target.closest('[data-faz]')?.dataset.faz, a = arq;
  if (f === 'baixar') { a.baixar = true; mostra(a); }
  if (f === 'senha') {
    try { a.det = await chama('detalhes', { id: a.id, senha: $('senha').value }); aoLer(a); if (a === arq) mostra(a); }
    catch (x) { const p = $('recado').querySelector('p'); if (p) p.textContent = x.codigo === 'senha' ? 'A senha não confere.' : x.texto; $('senha')?.select(); }
  }
};
$('recado').onkeydown = e => { if (e.key === 'Enter' && e.target.id === 'senha') $('recado').querySelector('[data-faz=senha]').click(); };

let espera; new ResizeObserver(() => { clearTimeout(espera); espera = setTimeout(() => { if (arq?.det && $('quadro').clientWidth) desenha(); }, 120); }).observe($('quadro'));

/* ---------- Levar um trecho para um campo ----------
   Um clique pega a linha inteira; arrastar pega da primeira à última palavra, na ordem de leitura. */
let inicio = null, arrastou = false, escolhidas = [];
/** A palavra mais próxima do ponto. A distância na vertical pesa mais, para não pular de linha. */
function perto(x, y, alcance = Infinity) {
  let melhor = -1, menor = Infinity;
  palavras.forEach((p, i) => { const dx = Math.max(p.x - x, 0, x - p.x - p.w), dy = Math.max(p.y - y, 0, y - p.y - p.h); if (dy <= p.h * alcance && dx + dy * 6 < menor) { menor = dx + dy * 6; melhor = i; } });
  return melhor;
}
const ponto = e => { const r = $('texto').getBoundingClientRect(); return [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height]; };
const daLinha = i => i < 0 ? [] : palavras.flatMap((p, j) => p.l === palavras[i].l ? [j] : []);
const marca = (quais, classe) => { const s = new Set(quais); caixas.forEach((c, i) => c.classList.toggle(classe, s.has(i))); };
export function fechaLevar() { $('levar').hidden = true; escolhidas = []; marca([], 'pega'); }
const T = $('texto');
T.onpointerdown = e => { if (e.button || !palavras.length) return; fechaLevar(); inicio = ponto(e); arrastou = false; T.setPointerCapture(e.pointerId); };
T.onpointermove = e => {
  const [x, y] = ponto(e);
  if (!inicio) return marca(daLinha(perto(x, y, 1)), 'sobre');
  if (Math.hypot(x - inicio[0], y - inicio[1]) > .012) arrastou = true;
  if (arrastou) { marca([], 'sobre'); const [a, b] = [perto(...inicio), perto(x, y)].sort((m, n) => m - n); escolhidas = Array.from({ length: b - a + 1 }, (_, i) => a + i); marca(escolhidas, 'pega'); }
};
T.onpointerleave = () => marca([], 'sobre');
T.onpointercancel = () => { inicio = null; fechaLevar(); };
T.onpointerup = () => { if (!inicio) return; if (!arrastou) escolhidas = daLinha(perto(...inicio, 1)); inicio = null; oferece(); };
function oferece() {
  if (!escolhidas.length) return;
  marca([], 'sobre'); marca(escolhidas, 'pega');
  const t = escolhidas.map((i, n) => (n ? palavras[i].l === palavras[escolhidas[n - 1]].l ? ' ' : '\n' : '') + palavras[i].t).join(''), limpo = limparTrecho(t);
  const l = $('levar'), campos = ABNT.TIPOS[arq.tipo].campos.filter(c => c[0] !== 'trabalho');
  l.innerHTML = `Levar <q>${esc(limpo.length > 70 ? limpo.slice(0, 70) + '…' : limpo)}</q> para:<div>${campos.map(([k, n]) => `<button type="button" class="miudo" data-p="${k}">${n}</button>`).join('')}</div>`;
  l.hidden = false;
  const o = $('previa').getBoundingClientRect(), r = escolhidas.map(i => caixas[i].getBoundingClientRect());
  const esq = Math.min(...r.map(q => q.left)) - o.left, cima = Math.min(...r.map(q => q.top)) - o.top, baixo = Math.max(...r.map(q => q.bottom)) - o.top + 6, alto = l.offsetHeight;
  l.style.left = Math.max(0, Math.min(esq, o.width - l.offsetWidth)) + 'px';
  l.style.top = (baixo + alto <= o.height ? baixo : Math.max(0, cima - alto - 6)) + 'px';
  l.onclick = e => { const b = e.target.closest('[data-p]'); if (b) { aoLevar(b.dataset.p, t); fechaLevar(); } };
}
addEventListener('pointerdown', e => { if (!$('levar').contains(e.target) && !T.contains(e.target)) fechaLevar(); });
addEventListener('keydown', e => { if (e.key === 'Escape') fechaLevar(); });
