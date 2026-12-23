// Junta em um arquivo os textos de licença de tudo o que vai dentro do app. Uso: node scripts/reunir-licencas.mjs mac|windows saida.md
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const [qual, saida] = process.argv.slice(2), alvo = { mac: 'aarch64-apple-darwin', windows: 'x86_64-pc-windows-msvc' }[qual];
if (!alvo || !saida) throw new Error('Uso: node scripts/reunir-licencas.mjs mac|windows saida.md');
const d = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', alvo, '--manifest-path', 'src-tauri/Cargo.toml'], { maxBuffer: 1 << 28 }));
// Só o que entra no app: sem o que serve apenas para montar ou testar.
const nos = new Map(d.resolve.nodes.map(n => [n.id, n])), usados = new Set(), fila = [d.resolve.root];
while (fila.length) { const id = fila.pop(); if (usados.has(id)) continue; usados.add(id); for (const x of nos.get(id).deps) if (x.dep_kinds.some(k => k.kind === null)) fila.push(x.pkg); }
const pacotes = d.packages.filter(p => usados.has(p.id) && p.id !== d.resolve.root).sort((a, b) => a.name.localeCompare(b.name));

const textos = new Map(), semTexto = [];
for (const p of pacotes) {
  const pasta = dirname(p.manifest_path), l = readdirSync(pasta).filter(n => /^(licen[cs]e|copying|notice|unlicense)/i.test(n) && !/\.(rs|toml)$/.test(n));
  let achou = false;
  for (const n of l) { let t; try { t = readFileSync(join(pasta, n), 'utf8').replace(/\r/g, '').trim(); } catch { continue; } achou = true; textos.set(t, [...(textos.get(t) ?? []), `${p.name} ${p.version}`]); }
  if (!achou) semTexto.push(p.name);
}
const bloco = t => '````text\n' + t + '\n````\n';
const nativas = [['PDFium', 'src-tauri/pdfium/LICENCA-PDFIUM.txt'], ['Tesseract OCR 5.5.6 e os modelos de idioma tessdata_fast', 'src-tauri/tesseract/LICENCA-TESSERACT.txt'], ['Leptonica 1.87.0', 'src-tauri/tesseract/LICENCA-LEPTONICA.txt'], ['PaddleOCR (PP-OCRv5)', 'src-tauri/lupa/LICENCA-PADDLEOCR.txt'], ...readdirSync('src/fontes').filter(n => /OFL|LICEN/i.test(n)).map(n => [`Letra ${n.replace(/^OFL-|\.txt$/g, '')}`, 'src/fontes/' + n])];
let s = `# Licenças das peças usadas no Rato de Biblioteca\n\nO Rato utiliza componentes de código aberto, cada um sob a própria licença. O código-fonte de cada biblioteca da tabela está no endereço indicado.\n\nEste programa se baseia em parte no trabalho do Independent JPEG Group (this software is based in part on the work of the Independent JPEG Group).\n\n## Peças principais\n\n`;
for (const [n, f] of nativas) s += `### ${n}\n\n${bloco(readFileSync(f, 'utf8').replace(/\r/g, '').trim())}\n`;
s += `## Bibliotecas (${pacotes.length})\n\n| Biblioteca | Licença | Código-fonte |\n|---|---|---|\n` + pacotes.map(p => `| ${p.name} ${p.version} | ${p.license} | https://crates.io/crates/${p.name}/${p.version} |`).join('\n') + '\n\n## Textos das bibliotecas\n\n';
for (const [t, l] of textos) s += `### ${l.join(', ')}\n\n${bloco(t)}\n`;
writeFileSync(saida, s);
console.log(`${qual}: ${pacotes.length} bibliotecas, ${textos.size} textos, ${(s.length / 1e3).toFixed(0)} KB; sem arquivo de licença no pacote: ${semTexto.join(', ') || 'nenhuma'}`);
