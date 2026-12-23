/* Guarda as regras da base: nada de rede, nada embutido no HTML, permissões mínimas, nenhum exemplo fictício. */
const { test } = require('node:test');
const { ok, deepStrictEqual } = require('node:assert');
const { readFileSync, readdirSync, existsSync } = require('node:fs');
const { join } = require('node:path');
const raiz = join(__dirname, '..'), le = (...p) => readFileSync(join(raiz, ...p), 'utf8');
const arquivos = readdirSync(join(raiz, 'src')).filter(f => /\.(html|css|js)$/.test(f));

test('a interface não aponta para nenhum endereço de internet', () => {
  for (const f of arquivos) deepStrictEqual(le('src', f).match(/(?:https?:)?\/\/[a-z0-9-]+\.[a-z]{2,}/gi), null, f);
});
test('a interface não usa recursos de rede', () => {
  for (const f of arquivos.filter(f => f.endsWith('.js'))) ok(!/\bfetch\s*\(|XMLHttpRequest|WebSocket|EventSource|sendBeacon|importScripts/.test(le('src', f)), f);
});
test('sem estilo nem script embutido, que a CSP recusaria', () => {
  const h = le('src', 'index.html');
  ok(!/<style|\son[a-z]+=|<script(?![^>]*\ssrc=)/i.test(h));
  for (const f of arquivos) ok(!/\sstyle="/.test(le('src', f)), f);
});
test('tudo o que o HTML e o CSS pedem existe dentro do app', () => {
  const pedidos = [...le('src', 'index.html').matchAll(/(?:src|href)="([^"#]+)"/g), ...le('src', 'estilo.css').matchAll(/url\(([^)]+)\)/g)].map(m => m[1]);
  ok(pedidos.length >= 8); for (const p of pedidos) ok(existsSync(join(raiz, 'src', p)), p);
});
test('CSP fechada: só o próprio app e a conversa interna com o Rust', () => {
  const { csp } = JSON.parse(le('src-tauri', 'tauri.conf.json')).app.security;
  deepStrictEqual(csp, { 'default-src': "'self'", 'connect-src': 'ipc: http://ipc.localhost', 'object-src': "'none'", 'base-uri': "'none'", 'form-action': "'none'" });
});
test('permissões: só os controles da janela e ouvir os avisos do app', () => {
  const pasta = join(raiz, 'src-tauri', 'capabilities');
  const todas = readdirSync(pasta).flatMap(f => JSON.parse(readFileSync(join(pasta, f), 'utf8')).permissions);
  for (const p of todas) ok(/^core:window:allow-|^core:event:allow-listen$/.test(p), p);
});
test('nenhum arquivo fictício vai dentro do app', () => {
  for (const f of arquivos.filter(f => f !== 'abnt.js')) ok(!/Ulpiano|Sótão|scan_\d|Queijo e obriga/i.test(le('src', f).replace(/\/\*[\s\S]*?\*\//g, '')), f);
});
test('a tela só chama o que o Rust oferece, e só usa elementos que existem', () => {
  const js = arquivos.filter(f => f.endsWith('.js')).map(f => le('src', f)).join('\n'), rust = le('src-tauri', 'src', 'main.rs');
  const pedidos = new Set([...js.matchAll(/chama\('(\w+)'/g)].map(m => m[1])), oferta = new Set([...rust.matchAll(/^ +(?:arquivos|ocr|compactar|exportar)::(\w+),/gm)].map(m => m[1]));
  ok(pedidos.size > 10); for (const p of pedidos) ok(oferta.has(p), p); for (const o of oferta) ok(pedidos.has(o), 'sem uso: ' + o);
  const ids = new Set([...(le('src', 'index.html') + js).matchAll(/\sid="([\w-]+)"/g)].map(m => m[1]));
  for (const [, id] of js.matchAll(/\$\('([\w-]+)'\)/g)) ok(ids.has(id), id);
});
