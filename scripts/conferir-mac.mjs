// Conferência no Mac, com o app de teste (versão de desenvolvimento). Usa uma pasta pessoal provisória, para não tocar na de verdade.
// Uso: node scripts/conferir-mac.mjs "caminho/do/App.app"
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { EXEMPLOS, pdf } from './pdfs-ficticios.mjs';
import { mkdirSync, writeFileSync } from 'node:fs';
import { conferirNovos, conferirOcr, conferirVolta, fotografados, retrato } from './retrato.mjs';

const base = realpathSync(mkdtempSync(join(tmpdir(), 'rato-conferir-'))), pasta = join(base, 'pdfs'), pessoal = join(base, 'pessoal');
mkdirSync(pasta); mkdirSync(pessoal);
for (const [n, p, d] of EXEMPLOS) writeFileSync(join(pasta, n), pdf(p, d));
const antes = retrato(pasta), fotos = fotografados(join(base, 'foto')); let falhas = 0;
const confere = (ok, t) => { console.log((ok ? 'ok     ' : 'FALHOU ') + t); if (!ok) falhas++; };
// O leitor de texto do macOS guarda cálculos numa pasta escondida com o nome do app, e o app a apaga ao fim da tarefa.
const diz = (c, ...a) => execFileSync(c, a, { encoding: 'utf8' }).trim();
const escondida = join(diz('getconf', 'DARWIN_USER_CACHE_DIR'), diz('plutil', '-extract', 'CFBundleIdentifier', 'raw', join(process.argv[2], 'Contents/Info.plist')), 'com.apple.metal');
const roteiro = join(base, 'roteiro.js');
writeFileSync(roteiro, readFileSync(new URL('roteiro.js', import.meta.url), 'utf8') + `
;(async () => { const manda = t => window.__TAURI_INTERNALS__.invoke('diagnostico', { mensagem: t }), R = window.roteiro, espera = R.espera;
  try { await R.entrada(); const novos = await R.renomeia(); manda('PARTES ' + JSON.stringify(R.r)); manda('NOVOS ' + novos); await espera(1500); manda('VOLTA ' + await R.desfaz()); await espera(500); R.r.length = 0; await R.ocr(); await R.compactar(); manda('PARTES ' + JSON.stringify(R.r)); manda('OCR feito'); }
  catch (e) { manda('PARTES ' + JSON.stringify(R.r)); manda('PAROU ' + e.message); } })();`);
const app = spawn(join(process.argv[2], 'Contents/MacOS/rato-de-biblioteca'), [pasta, ...fotos], { env: { ...process.env, HOME: pessoal, RATO_ROTEIRO: roteiro } });
const fim = n => { app.kill(); rmSync(base, { recursive: true, force: true }); console.log(n ? `\n${n} problema(s)` : '\nTudo certo no Mac'); process.exit(n ? 1 : 0); };
setTimeout(() => { confere(false, 'passou de 2 minutos'); fim(falhas); }, 120_000);
let sobra = '';
app.stderr.on('data', d => {
  const linhas = (sobra + d).split('\n'); sobra = linhas.pop();
  for (const l of linhas) {
    const [, tipo, resto] = l.match(/^\[página\] (PARTES|NOVOS|VOLTA|OCR|PAROU|ERRO) (.*)$/) ?? [];
    if (tipo === 'PARTES') for (const [ok, t] of JSON.parse(resto)) confere(ok, t);
    if (tipo === 'NOVOS') conferirNovos(antes, retrato(pasta), JSON.parse(resto), confere);
    if (tipo === 'VOLTA') conferirVolta(antes, retrato(pasta), confere);
    if (tipo === 'OCR') { conferirOcr(fotos, pessoal, confere); confere(!existsSync(escondida), 'o leitor do macOS não deixou pasta escondida'); fim(falhas); }
    if (tipo === 'ERRO') confere(false, 'console: ' + resto);
    if (tipo === 'PAROU') { confere(false, resto); fim(falhas); }
  }
});
