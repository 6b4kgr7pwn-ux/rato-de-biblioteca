// Conferência automática no Windows: abre o app instalado com 20 PDFs inventados, renomeia e desfaz os 20,
// faz o OCR de dois PDFs fotografados, procura erros no console, passa pelas abas e tira fotos.
// Uso: node scripts/conferir-windows.mjs "C:\\caminho\\rato-de-biblioteca.exe" pasta-das-fotos
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as espera } from 'node:timers/promises';
import { EXEMPLOS, pdf } from './pdfs-ficticios.mjs';
import { conferirNovos, conferirOcr, conferirVolta, fotografados, retrato } from './retrato.mjs';

const [exe, pasta] = process.argv.slice(2), PORTA = 9222;
mkdirSync(pasta, { recursive: true });
// A porta de inspeção é aberta pelo passo anterior, no registro da máquina de teste. O app não a abre sozinho.
const pdfs = resolve(mkdtempSync(join(tmpdir(), 'rato-')));
for (const [n, p, d] of EXEMPLOS) writeFileSync(join(pdfs, n), pdf(p, d));
const fotos = fotografados(join(resolve(mkdtempSync(join(tmpdir(), 'rato-'))), 'João'));
const antes = retrato(pdfs), app = spawn(exe, [pdfs, ...fotos]);
let saiu = null; app.on('exit', c => { saiu = c ?? 'sinal'; });
const falhas = [], confere = (ok, t) => { console.log((ok ? 'ok     ' : 'FALHOU ') + t); if (!ok) falhas.push(t); };
const prazo = setTimeout(() => { console.error('FALHOU: passou de 180 segundos'); app.kill(); process.exit(1); }, 180_000);

const provas = nome => console.log(spawnSync('pwsh', ['-NoProfile', '-File', 'scripts/provas-windows.ps1', '-Pasta', pasta, '-Nome', nome], { encoding: 'utf8' }).stdout);

/* Pergunta ao próprio Windows, e não à página, em que estado a janela está. Procura pelo título, porque o app
   tem outra janela, invisível e sem nome, que serve só para receber avisos do sistema. */
const estado = () => spawnSync('pwsh', ['-NoProfile', '-Command', `$j = Add-Type -PassThru -Name J -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h); [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);'; $h = $j::FindWindowW([NullString]::Value, 'Rato de Biblioteca'); if ($h -eq 0) { 'não achada' } elseif ($j::IsIconic($h)) { 'minimizada' } elseif ($j::IsZoomed($h)) { 'maximizada' } else { 'normal' }`], { encoding: 'utf8' }).stdout.trim();

let alvo, visto = '';
for (let i = 0; i < 60 && !alvo && saiu === null; i++) {
  await espera(500);
  alvo = await fetch(`http://127.0.0.1:${PORTA}/json`).then(r => r.json()).then(l => { visto = JSON.stringify(l); return l.find(p => p.type === 'page' && p.url.includes('tauri.localhost')); }).catch(e => { visto = `${e} ${e.cause ?? ''}`; });
}
if (!alvo) { console.error(`FALHOU: a conferência não achou a janela (saída ${saiu}). Última resposta: ${visto}`); provas('falha'); app.kill(); process.exit(1); }

const ws = new WebSocket(alvo.webSocketDebuggerUrl), pend = new Map(), erros = []; let n = 0;
await new Promise((ok, ruim) => { ws.onopen = ok; ws.onerror = ruim; });
ws.onmessage = ({ data }) => {
  const m = JSON.parse(data);
  if (m.id) { pend.get(m.id)?.(m); pend.delete(m.id); return; }
  if (m.method === 'Runtime.exceptionThrown') erros.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
  if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') erros.push(m.params.args.map(a => a.value ?? a.description).join(' '));
  if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') erros.push(`${m.params.entry.text} ${m.params.entry.url ?? ''}`);
  if (m.method === 'Network.requestWillBeSent' && !/^(https?:\/\/(tauri|ipc)\.localhost|data:|blob:)/.test(m.params.request.url)) erros.push('pedido de rede: ' + m.params.request.url);
};
const cdp = (method, params = {}) => new Promise(ok => { pend.set(++n, ok); ws.send(JSON.stringify({ id: n, method, params })); });
const js = async e => { const r = await cdp('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.result.exceptionDetails) erros.push(r.result.exceptionDetails.exception?.description); return r.result.result?.value; };
const foto = async nome => { const r = await cdp('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${pasta}/${nome}.png`, Buffer.from(r.result.data, 'base64')); };

for (const d of ['Runtime', 'Log', 'Network', 'Page']) await cdp(d + '.enable');
await cdp('Page.reload'); await espera(2500);

confere(await js(`document.documentElement.dataset.sistema`) === 'win', 'reconheceu o Windows');
confere(await js(`document.fonts.ready.then(() => [...new Set([...document.fonts].filter(f => f.status === 'loaded').map(f => f.family.replace(/"/g, '')))].sort().join())`) === 'Archivo,Pixelify Sans', 'as duas fontes vêm de dentro do app');
confere(await js(`[...document.querySelectorAll('.controles button')].filter(b => b.offsetWidth > 0).length`) === 3, 'minimizar, maximizar e fechar aparecem');
const cabe = await js(`JSON.stringify({ topo: screenY, base: screenY + innerHeight, esquerda: screenX, direita: screenX + innerWidth, alto: screen.availHeight, largo: screen.availWidth })`), c = JSON.parse(cabe);
confere(c.topo >= 0 && c.esquerda >= 0 && c.base <= c.alto && c.direita <= c.largo, 'a janela cabe na tela ' + cabe);
provas('tela-inteira');
for (const a of ['renomear', 'ocr', 'compactar', 'info', 'ajustes']) {
  await js(`document.getElementById('t-${a}').click()`); await espera(700);
  confere(await js(`!document.getElementById('${a}').hidden && document.getElementById('${a}').offsetHeight > 100`), 'aba ' + a);
  await foto(a);
}
await js(`document.getElementById('t-renomear').click()`);
await js(readFileSync(new URL('roteiro.js', import.meta.url), 'utf8'));
/* Cada parte do roteiro devolve o que viu, ou a frase do problema. */
const parte = async f => { const r = JSON.parse(await js(`roteiro.${f}().then(v => JSON.stringify({ v }), e => JSON.stringify({ e: e.message }))`)); if (r.e) confere(false, `${f}: ${r.e}`); return r.v; };
await parte('entrada'); await foto('ficha');
for (const [ok, t] of JSON.parse(await js(`JSON.stringify(roteiro.r)`))) confere(ok, t);
const novos = await parte('renomeia'); await foto('renomeados');
if (novos) { conferirNovos(antes, retrato(pdfs), JSON.parse(novos), confere); await parte('desfaz'); conferirVolta(antes, retrato(pdfs), confere); }
await js(`roteiro.r.length = 0`);
if (await parte('ocr')) { await foto('copia'); conferirOcr(fotos, homedir(), confere); await js(`document.getElementById('t-ocr').click()`); await espera(400); await foto('ocr-pronto'); }
for (const [ok, t] of JSON.parse(await js(`JSON.stringify(roteiro.r)`))) confere(ok, t);
for (const m of ['traca', 'gallus', 'disco', 'rato']) { await js(`document.querySelector('[data-m=${m}]').click()`); confere(await js(`document.querySelector('[data-m=${m}]').getAttribute('aria-pressed') === 'true' && !!document.querySelector('#boneco svg')`), 'assistente ' + m); }
for (const [botao, quer] of [['maximizar', 'maximizada'], ['maximizar', 'normal'], ['minimizar', 'minimizada']]) {
  await js(`document.getElementById('${botao}').click()`); await espera(800);
  const e = estado(); confere(e === quer, `botão ${botao}: janela ${e}`);
}
confere(erros.length === 0, 'console sem erros' + erros.map(e => '\n         ' + e).join(''));
cdp('Runtime.evaluate', { expression: `document.getElementById('fechar').click()` });
for (let i = 0; i < 20 && saiu === null; i++) await espera(250);
confere(saiu === 0, `fechar encerra o app (saída ${saiu})`);

clearTimeout(prazo); if (saiu === null) app.kill();
console.log(falhas.length ? `\n${falhas.length} problema(s) no Windows` : '\nTudo certo no Windows');
process.exit(falhas.length ? 1 : 0);
