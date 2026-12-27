// Traz a biblioteca que desenha as páginas (PDFium, do Google) para src-tauri/pdfium. Só na hora de montar o app:
// quem usa o app já a recebe pronta, dentro do pacote. Versão e impressão digital fixas; se não baterem, para.
// Uso: node scripts/pdfium.mjs
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, copyFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const VERSAO = '8179'; // a mesma que a biblioteca pdfium-render usa (veja src-tauri/Cargo.toml)
const PACOTES = {
  darwin: ['pdfium-mac-arm64.tgz', '44b7c6f55dd33454d0909728bd0adf6c86a8e141b36f07a6b6f50e228e1dfb46', 'lib/libpdfium.dylib'],
  win32: ['pdfium-win-x64.tgz', '836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6', 'bin/pdfium.dll']
};
const pacote = PACOTES[process.platform];
if (!pacote) { console.error('Sistema sem PDFium previsto: ' + process.platform); process.exit(1); }
const [arquivo, soma, dentro] = pacote, nome = dentro.split('/').pop();
const destino = new URL('../src-tauri/pdfium/', import.meta.url), marca = new URL('versao.txt', destino);
if (existsSync(marca) && existsSync(new URL(nome, destino)) && existsSync(new URL('terceiros/', destino)) && readFileSync(marca, 'utf8') === VERSAO + ' ' + soma) { console.log('PDFium ' + VERSAO + ' já está aqui'); process.exit(0); }

const r = await fetch(`https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F${VERSAO}/${arquivo}`);
if (!r.ok) throw new Error('O GitHub respondeu ' + r.status);
const dados = Buffer.from(await r.arrayBuffer()), achada = createHash('sha256').update(dados).digest('hex');
if (achada !== soma) throw new Error(`Impressão digital diferente da esperada em ${arquivo}: ${achada}`);
const temp = mkdtempSync(join(tmpdir(), 'pdfium-'));
try {
  writeFileSync(join(temp, 'p.tgz'), dados);
  execFileSync('tar', ['-xzf', 'p.tgz'], { cwd: temp });
  mkdirSync(destino, { recursive: true });
  copyFileSync(join(temp, dentro), new URL(nome, destino));
  copyFileSync(join(temp, 'LICENSE'), new URL('LICENCA-PDFIUM.txt', destino));
  // As licenças do próprio PDFium e das peças que ele traz dentro (FreeType, ICU, libjpeg-turbo e outras).
  cpSync(join(temp, 'licenses'), new URL('terceiros/', destino), { recursive: true });
  writeFileSync(marca, VERSAO + ' ' + soma);
} finally { rmSync(temp, { recursive: true, force: true }); }
console.log(`PDFium ${VERSAO} conferido e guardado: ${nome}, ${(readFileSync(new URL(nome, destino)).length / 1e6).toFixed(1)} MB`);
