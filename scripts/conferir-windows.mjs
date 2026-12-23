// Conferência automática no Windows: abre o app instalado com 20 PDFs inventados, renomeia e desfaz os 20,
// faz o OCR de dois PDFs fotografados, procura erros no console, passa pelas abas e tira fotos.
// Uso: node scripts/conferir-windows.mjs "C:\\caminho\\rato-de-biblioteca.exe" pasta-das-fotos
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { setTimeout as espera } from 'node:timers/promises';
import { EXEMPLOS, pdf } from './pdfs-ficticios.mjs';
import { IGUAIS, conferirNovos, conferirOcr, conferirVolta, fotografados, prende, retrato, sobrasDeQueda } from './retrato.mjs';

const [exe, pasta] = process.argv.slice(2), PORTA = 9222;
mkdirSync(pasta, { recursive: true });
// A porta de inspeção é aberta pelo passo anterior, no registro da máquina de teste. O app não a abre sozinho.
const pdfs = resolve(mkdtempSync(join(tmpdir(), 'rato-')));
for (const [n, p, d] of EXEMPLOS) writeFileSync(join(pdfs, n), pdf(p, d));
const fotos = fotografados(join(resolve(mkdtempSync(join(tmpdir(), 'rato-'))), 'João'));
const limpou = sobrasDeQueda(homedir()), temporarios = join(homedir(), 'Rato de Biblioteca', 'Temporários');
const antes = retrato(pdfs), app = spawn(exe, [pdfs, ...fotos]);
let saiu = null; app.on('exit', c => { saiu = c ?? 'sinal'; });
const falhas = [], confere = (ok, t) => { console.log((ok ? 'ok     ' : 'FALHOU ') + t); if (!ok) falhas.push(t); };
const prazo = setTimeout(() => { console.error('FALHOU: passou de 300 segundos'); app.kill(); process.exit(1); }, 300_000);

const provas = nome => console.log(spawnSync('pwsh', ['-NoProfile', '-File', 'scripts/provas-windows.ps1', '-Pasta', pasta, '-Nome', nome], { encoding: 'utf8' }).stdout);

/* Pergunta ao próprio Windows, e não à página, em que estado a janela está. Procura pelo título, porque o app
   tem outra janela, invisível e sem nome, que serve só para receber avisos do sistema. */
const estado = () => spawnSync('pwsh', ['-NoProfile', '-Command', `$j = Add-Type -PassThru -Name J -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h); [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);'; $h = $j::FindWindowW([NullString]::Value, 'Rato de Biblioteca'); if ($h -eq 0) { 'não achada' } elseif ($j::IsIconic($h)) { 'minimizada' } elseif ($j::IsZoomed($h)) { 'maximizada' } else { 'normal' }`], { encoding: 'utf8' }).stdout.trim();

/* O app não pode pedir peças que só existem em computador de programador, como VCRUNTIME140.dll. Lê a lista no próprio .exe. */
function pede(arquivo) {
  const b = readFileSync(arquivo), pe = b.readUInt32LE(0x3c), op = pe + 24, partes = Array.from({ length: b.readUInt16LE(pe + 6) }, (_, i) => op + b.readUInt16LE(pe + 20) + 40 * i);
  const onde = rva => { const p = partes.find(p => rva >= b.readUInt32LE(p + 12) && rva < b.readUInt32LE(p + 12) + Math.max(b.readUInt32LE(p + 8), b.readUInt32LE(p + 16))); return rva - b.readUInt32LE(p + 12) + b.readUInt32LE(p + 20); };
  const achados = [];
  for (let i = onde(b.readUInt32LE(op + 112 + 8)); b.readUInt32LE(i + 12); i += 20) { const n = onde(b.readUInt32LE(i + 12)); achados.push(b.toString('latin1', n, b.indexOf(0, n))); }
  return achados;
}
for (const n of [exe, join(dirname(exe), 'pdfium.dll')]) {
  const l = pede(n), ruins = l.filter(d => /^(vcruntime|msvc[pr]|concrt|vcomp|ucrtbased|libstdc|libgcc)/i.test(d));
  confere(l.length > 3 && !ruins.length, `${basename(n)} só pede peças do próprio Windows (${l.length}) ${ruins.join(' ')}`);
}

let visto = '';
const achar = async acabou => {
  for (let i = 0; i < 60 && !acabou(); i++) {
    await espera(500);
    const a = await fetch(`http://127.0.0.1:${PORTA}/json`).then(r => r.json()).then(l => { visto = JSON.stringify(l); return l.find(p => p.type === 'page' && p.url.includes('tauri.localhost')); }).catch(e => { visto = `${e} ${e.cause ?? ''}`; });
    if (a) return a;
  }
};
const alvo = await achar(() => saiu !== null);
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
/* A tela tem de aparecer sozinha. Só depois a página é recarregada, para os erros do começo também serem vistos. */
const PRONTA = `document.readyState === 'complete' && !!document.querySelector('#boneco svg')`;
const aparece = async (o, ms = 20_000) => {
  const de = Date.now(); let v;
  while (!(v = await js(PRONTA)) && Date.now() - de < ms) await espera(100);
  confere(v, `${o} (${Date.now() - de} ms)` + (v ? '' : ': ' + await js(`location.href + ' ' + document.readyState + ' ' + document.documentElement.outerHTML.slice(0, 300)`)));
};
await aparece('a tela apareceu sozinha');
await cdp('Page.reload'); await espera(1000); await aparece('a tela voltou depois de recarregada'); await espera(1500);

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
await parte('entrada'); await foto('ficha'); await js(`roteiro.nomesIguais(${JSON.stringify(IGUAIS.casos)})`);
for (const [ok, t] of JSON.parse(await js(`JSON.stringify(roteiro.r)`))) confere(ok, t);
const novos = await parte('renomeia'); await foto('renomeados');
if (novos) { conferirNovos(antes, retrato(pdfs), JSON.parse(novos), confere); await parte('desfaz'); conferirVolta(antes, retrato(pdfs), confere); }
confere(limpou(), 'ao abrir, limpou as sobras de uma queda');
confere(readdirSync(temporarios).some(n => n.startsWith('janela-')) && !existsSync(join(process.env.LOCALAPPDATA, 'br.ratodebiblioteca')), 'os arquivos da janela ficam na pasta do app, e não escondidos: ' + readdirSync(temporarios).join(', '));
await js(`roteiro.r.length = 0`);
const solta = prende(homedir()); await parte('infoPreso'); await foto('info-cheia'); solta(); await espera(300); await parte('infoSolto');
if (await parte('ocr')) { await foto('copia'); if (await parte('compactar')) { await foto('compactar-pronto'); conferirOcr(fotos, homedir(), confere); } await js(`document.getElementById('t-ocr').click()`); await espera(400); await foto('ocr-pronto'); }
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

/* Abre e fecha dez vezes, sem tocar em nada nos primeiros segundos, para pegar tela em branco que só aparece às vezes. */
const VEZES = 10; let boas = 0; const ruins = [];
for (let i = 1; i <= VEZES && saiu !== null; i++) {
  let fim = null; const outro = spawn(exe, [pdfs]); outro.on('exit', c => { fim = c ?? 'sinal'; });
  await espera(3000); const a = await achar(() => fim !== null); let v = false, como = 'sem janela';
  if (a) {
    const w = new WebSocket(a.webSocketDebuggerUrl); await new Promise(ok => { w.onopen = w.onerror = ok; });
    const pede = e => new Promise(ok => { w.onmessage = m => ok(JSON.parse(m.data).result?.result?.value); w.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: e, returnByValue: true } })); });
    for (let k = 0; k < 50 && !(v = await pede(PRONTA)); k++) await espera(200);
    if (!v) como = await pede(`location.href + ' ' + document.readyState + ' ' + document.documentElement.outerHTML.slice(0, 200)`);
    w.send(JSON.stringify({ id: 2, method: 'Runtime.evaluate', params: { expression: v ? `document.getElementById('fechar').click()` : '1' } }));
  }
  for (let k = 0; k < 20 && fim === null && v; k++) await espera(250);
  if (fim === null) { outro.kill(); await espera(1500); }
  if (v) boas++; else ruins.push(`${i}ª: ${como}`);
}
confere(boas === VEZES, `abriu com a tela certa ${boas} de ${VEZES} vezes` + ruins.map(r => '\n         ' + r).join(''));

clearTimeout(prazo); if (saiu === null) app.kill();
console.log(falhas.length ? `\n${falhas.length} problema(s) no Windows` : '\nTudo certo no Windows');
process.exit(falhas.length ? 1 : 0);
