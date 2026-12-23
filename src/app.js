/* Começo de tudo: abas, assistente, ajustes, Info e os controles da janela. */
import { $, aj, avisa, esc, fala, plural } from './comum.js';
import { chama, janela, ouve } from './ponte.js';
import { MASCOTES, pinta } from './mascotes.js';
import { receber } from './lista.js';
import * as ocr from './ocr.js';
import * as renomear from './renomear.js';

/* ---------- Janela ---------- */
if (janela) { $('minimizar').onclick = () => janela.minimize(); $('maximizar').onclick = () => janela.toggleMaximize(); $('fechar').onclick = () => janela.close(); }

/* No Windows a janela herda atalhos de navegador. Recarregar apagaria as fichas já preenchidas, e imprimir não serve aqui.
   O menu do botão direito fica só nos campos, para copiar e colar. */
addEventListener('keydown', e => { if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && /^[rp]$/i.test(e.key))) e.preventDefault(); });
addEventListener('contextmenu', e => { if (!e.target.closest('input,textarea')) e.preventDefault(); });

/* ---------- Abas ---------- */
const ABAS = ['renomear', 'ocr', 'compactar', 'info', 'ajustes'];
const DICAS = { compactar: 'Esta parte ainda não funciona. Você dirá o teto em MB, e eu procurarei a melhor qualidade que cabe nele.', info: 'Aqui está tudo o que eu guardo, e como apagar.', ajustes: 'Escolha quem fica aqui com você. Eu não me ofendo.' };
let aba = 'renomear';
function abrir(a, foco) {
  aba = a;
  for (const k of ABAS) { const t = $('t-' + k), on = k === a; t.setAttribute('aria-selected', on); t.tabIndex = on ? 0 : -1; $(k).hidden = !on; if (on && foco) t.focus(); }
  ocr.mostra(a === 'ocr'); ponto = 0;
  if (a === 'renomear') renomear.mostra(); else fala(a === 'ocr' ? ocr.dicas()[0] : DICAS[a]);
  if (a === 'info') info();
}
$('abas').onclick = e => { const b = e.target.closest('[role=tab]'); if (b) abrir(b.id.slice(2)); };
$('abas').onkeydown = e => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { e.preventDefault(); abrir(ABAS[(ABAS.indexOf(aba) + d + ABAS.length) % ABAS.length], true); } };

/* ---------- Assistente ---------- */
let ponto = 0;
$('boneco').onclick = () => { if (aba === 'renomear') return renomear.dica(true); const d = aba === 'ocr' ? ocr.dicas() : [DICAS[aba]]; ponto = (ponto + 1) % d.length; fala(d[ponto], true); };
/** Os atalhos de uma aba para a outra levam o arquivo junto. */
function ir(para, a) { if (para === 'ocr') ocr.so(a); abrir(para); if (para === 'renomear') renomear.abre(a); }
ocr.prepara(ir); renomear.prepara(ir);
function mascote() {
  const m = MASCOTES[aj.mascote];
  document.body.classList.toggle('sem-boneco', !m.desenho);
  $('boneco').innerHTML = m.desenho ? pinta(m) : ''; $('icone').innerHTML = pinta(m.desenho ? m : MASCOTES.rato);
  $('mascotes').innerHTML = Object.entries(MASCOTES).map(([k, x]) => `<button type="button" data-m="${k}" aria-pressed="${k === aj.mascote}">${x.desenho ? `<span>${pinta(x)}</span>` : ''}${x.nome}${x.nota ? `<small>${x.nota}</small>` : ''}</button>`).join('');
}
$('mascotes').onclick = e => { const b = e.target.closest('[data-m]'); if (!b) return; aj.mascote = b.dataset.m; grava(); mascote(); $('mascotes').querySelector(`[data-m=${aj.mascote}]`).focus(); fala(MASCOTES[aj.mascote].chegou || '', true); };

/* ---------- Ajustes ---------- */
let espera;
function grava() { clearTimeout(espera); espera = setTimeout(() => chama('gravar_ajustes', { ajustes: aj }).catch(e => avisa('Não gravei os ajustes', e.texto)), 150); }
document.addEventListener('ajustes', grava);
const cabe = c => Math.min(+c.max, Math.max(+c.min, Math.round(+c.value) || +c.min));
function mostraAjustes() { for (const k of ['limiteNome', 'maxAutores', 'compostos']) $(k).value = aj[k]; }
$('ajustes').addEventListener('input', e => { const c = e.target; if (!(c.id in aj)) return; aj[c.id] = c.type === 'number' ? cabe(c) : c.value; grava(); renomear.recalcula(); });
$('ajustes').addEventListener('change', e => { if (e.target.type === 'number') e.target.value = cabe(e.target); });
/** Aproveita do arquivo só o que faz sentido: ele pode ter sido editado à mão. */
function aplicaAjustes(g) {
  if (!g || typeof g !== 'object') return;
  if (g.mascote in MASCOTES) aj.mascote = g.mascote;
  if (g.modelo in ABNT.MODELOS) aj.modelo = g.modelo;
  if (typeof g.compostos === 'string') aj.compostos = g.compostos;
  if (Array.isArray(g.idiomas)) aj.idiomas = Object.keys(ocr.IDIOMAS).filter(k => g.idiomas.includes(k));
  for (const k of ['pular', 'endireitar']) if (typeof g[k] === 'boolean') aj[k] = g[k];
  for (const k of ['limiteNome', 'maxAutores']) if (Number.isFinite(g[k])) aj[k] = Math.min(+$(k).max, Math.max(+$(k).min, Math.round(g[k])));
}

/* ---------- Info ---------- */
const OQUE = { 'ajustes.json': 'Suas preferências', 'historico.json': 'Nomes antigos, para poder desfazer' };
const PASSOS = {
  mac: ['Feche o app.', 'Abra a pasta pelo botão acima e suba um nível.', 'Arraste “Rato de Biblioteca” para a Lixeira.', 'Para remover o app também, arraste-o da pasta Aplicativos para a Lixeira.'],
  win: ['Abra a pasta pelo botão acima, suba um nível e feche o app.', 'Apague “Rato de Biblioteca”.', 'Apague também a pasta br.ratodebiblioteca, em %LOCALAPPDATA%, que o Windows cria para a janela do app.', 'Para remover o app também, use Configurações, Aplicativos.']
};
async function info() {
  const g = await chama('guardado'), tam = b => b < 1000 ? plural(b, 'byte', 'bytes') : (b / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 }) + ' KB';
  $('ondeFica').textContent = g.pasta;
  $('guardado').innerHTML = (g.itens.map(i => `<tr><td><code>${esc(i.nome)}</code></td><td>${OQUE[i.nome] || 'Cópia de um arquivo que o app não conseguiu ler'}</td><td>${tam(i.bytes)}</td></tr>`).join('') || '<tr><td colspan="3">Nada ainda. A pasta nasce quando você renomeia um arquivo ou muda um ajuste.</td></tr>')
    + (g.itens.length ? `<tr><td><code>Temporários</code></td><td>Usados durante uma tarefa e apagados no fim</td><td>${g.temporarios ? plural(g.temporarios, 'item', 'itens') : 'Vazio'}</td></tr>` : '');
  $('passos').innerHTML = PASSOS[document.documentElement.dataset.sistema].map(p => `<li>${p}</li>`).join('');
}
$('abrirPasta').onclick = () => chama('abrir_pasta').then(info).catch(e => avisa('Não consegui abrir', e.texto));
$('verAntigas2').onclick = async () => { await renomear.antigas(); info(); };

/* ---------- Abertura ---------- */
ouve('arrasto', dentro => { $('solte').hidden = !dentro; });
ouve('arquivos', r => { if (aba !== 'renomear' && aba !== 'ocr') abrir('renomear'); receber(r); });
const comeco = await chama('inicio').catch(e => { avisa('O app não abriu direito', e.texto); });
aplicaAjustes(comeco?.ajustes);
mascote(); mostraAjustes(); ocr.mostraOpcoes(); abrir('renomear');
if (comeco) { $('verAntigas').hidden = !comeco.tem_historico; receber(comeco.recebidos); }
