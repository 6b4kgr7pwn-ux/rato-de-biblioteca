// Conferência no Mac, com o app de teste (versão de desenvolvimento). Usa uma pasta pessoal provisória, para não tocar na de verdade.
// Uso: node scripts/conferir-mac.mjs "caminho/do/App.app"
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { EXEMPLOS, pdf } from './pdfs-ficticios.mjs';
import { mkdirSync, writeFileSync } from 'node:fs';
import { IGUAIS, conferirNovos, conferirOcr, conferirVolta, fotografados, prende, retrato, sobrasDeQueda } from './retrato.mjs';

const base = realpathSync(mkdtempSync(join(tmpdir(), 'rato-conferir-'))), pasta = join(base, 'pdfs'), pessoal = join(base, 'pessoal');
mkdirSync(pasta); mkdirSync(pessoal);
for (const [n, p, d] of EXEMPLOS) writeFileSync(join(pasta, n), pdf(p, d));
const antes = retrato(pasta), fotos = fotografados(join(base, 'foto')); let falhas = 0;
const confere = (ok, t) => { console.log((ok ? 'ok     ' : 'FALHOU ') + t); if (!ok) falhas++; };
const diz = (c, ...a) => execFileSync(c, a, { encoding: 'utf8' }).trim();
const id = diz('plutil', '-extract', 'CFBundleIdentifier', 'raw', join(process.argv[2], 'Contents/Info.plist'));
if (!id.endsWith('.teste')) { console.error('Use a cópia de teste: esta conferência mexe nas preferências do app.'); process.exit(1); }
/* O que o macOS cria fora da pasta do app: as preferências da janela de escolha e os cálculos do leitor de texto. */
const preferencias = join(homedir(), 'Library/Preferences', id + '.plist'), calculos = join(diz('getconf', 'DARWIN_USER_CACHE_DIR'), id);
const suja = () => writeFileSync(preferencias, '<?xml version="1.0"?><plist version="1.0"><dict><key>x</key><string>y</string></dict></plist>');
const limpou = sobrasDeQueda(pessoal); let solta; suja();
const roteiro = join(base, 'roteiro.js');
writeFileSync(roteiro, readFileSync(new URL('roteiro.js', import.meta.url), 'utf8') + `
;(async () => { const manda = t => window.__TAURI_INTERNALS__.invoke('diagnostico', { mensagem: t }), R = window.roteiro, espera = R.espera;
  try { await R.entrada(); R.nomesIguais(${JSON.stringify(IGUAIS.casos)}); const novos = await R.renomeia(); manda('PARTES ' + JSON.stringify(R.r)); manda('NOVOS ' + novos); await espera(1500); manda('VOLTA ' + await R.desfaz()); await espera(500); R.r.length = 0; manda('PRENDE'); await R.infoPreso(); manda('SOLTA'); await espera(300); await R.infoSolto(); await R.ocr(); await R.compactar(); manda('PARTES ' + JSON.stringify(R.r)); await manda('OCR feito'); await espera(500); window.__TAURI_INTERNALS__.invoke('fechar'); }
  catch (e) { manda('PARTES ' + JSON.stringify(R.r)); manda('PAROU ' + e.message); } })();`);
// Proibido de ler o Homebrew, como em um Mac que não o tem.
const app = spawn('sandbox-exec', ['-p', '(version 1)(allow default)(deny file-read* (subpath "/opt/homebrew") (subpath "/usr/local"))', join(process.argv[2], 'Contents/MacOS/rato-de-biblioteca'), pasta, ...fotos], { env: { ...process.env, HOME: pessoal, RATO_ROTEIRO: roteiro } });
let fechou = null; app.on('exit', c => { fechou = c; if (acabou) depois(); }); let acabou = false;
const fim = n => { app.kill(); rmSync(base, { recursive: true, force: true }); console.log(n ? `\n${n} problema(s)` : '\nTudo certo no Mac'); process.exit(n ? 1 : 0); };
setTimeout(() => { confere(false, 'passou de 2 minutos'); fim(falhas); }, 120_000);
/* O aceite da etapa 5: fechado o app e seguido o passo a passo, a busca no disco não acha nada. */
function depois() {
  confere(fechou === 0, `o app fechou (saída ${fechou})`);
  confere(!existsSync(preferencias) && !existsSync(calculos), 'ao fechar, o app apagou o que o macOS criou para ele');
  rmSync(join(pessoal, 'Rato de Biblioteca'), { recursive: true });
  const acha = pasta => spawnSync('/usr/bin/find', [pasta, '-maxdepth', '5', '(', '-iname', `*${id}*`, '-o', '-iname', 'Rato de Biblioteca*', ')'], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean);
  const achados = [join(homedir(), 'Library'), dirname(calculos), tmpdir(), pessoal].flatMap(acha);
  confere(!achados.length, 'a busca pelo nome e pelo identificador não acha nada' + achados.map(a => '\n         ' + a).join('')); fim(falhas);
}
let sobra = '';
app.stderr.on('data', d => {
  const linhas = (sobra + d).split('\n'); sobra = linhas.pop();
  for (const l of linhas) {
    const [, tipo, resto] = l.match(/^\[página\] (PARTES|NOVOS|VOLTA|PRENDE|SOLTA|OCR|PAROU|ERRO) ?(.*)$/) ?? [];
    if (tipo === 'PARTES') for (const [ok, t] of JSON.parse(resto)) confere(ok, t);
    if (tipo === 'NOVOS') conferirNovos(antes, retrato(pasta), JSON.parse(resto), confere);
    if (tipo === 'VOLTA') conferirVolta(antes, retrato(pasta), confere);
    if (tipo === 'PRENDE') { confere(limpou() && !existsSync(preferencias), 'ao abrir, limpou as sobras de uma queda'); solta = prende(pessoal); suja(); }
    if (tipo === 'SOLTA') solta();
    if (tipo === 'OCR') { conferirOcr(fotos, pessoal, confere); acabou = true; if (fechou !== null) depois(); }
    if (tipo === 'ERRO') confere(false, 'console: ' + resto);
    if (tipo === 'PAROU') { confere(false, resto); fim(falhas); }
  }
});
