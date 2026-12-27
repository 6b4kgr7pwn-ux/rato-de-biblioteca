// Junta em um arquivo os textos de licença de tudo o que vai dentro do app. Uso: node scripts/reunir-licencas.mjs mac|windows|todos saida.md
// Precisa das peças já trazidas por scripts/pdfium.mjs, tesseract.mjs e lupa.mjs.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const [qual, saida] = process.argv.slice(2), ALVOS = { mac: ['aarch64-apple-darwin'], windows: ['x86_64-pc-windows-msvc'], todos: ['aarch64-apple-darwin', 'x86_64-pc-windows-msvc'] }[qual];
if (!ALVOS || !saida) throw new Error('Uso: node scripts/reunir-licencas.mjs mac|windows|todos saida.md');
// Só o que entra no app: sem o que serve apenas para montar ou testar.
const porId = new Map();
for (const alvo of ALVOS) {
  const d = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', alvo, '--manifest-path', 'src-tauri/Cargo.toml'], { maxBuffer: 1 << 28 }));
  const nos = new Map(d.resolve.nodes.map(n => [n.id, n])), usados = new Set(), fila = [d.resolve.root];
  while (fila.length) { const id = fila.pop(); if (usados.has(id)) continue; usados.add(id); for (const x of nos.get(id).deps) if (x.dep_kinds.some(k => k.kind === null)) fila.push(x.pkg); }
  for (const p of d.packages) if (usados.has(p.id) && p.id !== d.resolve.root) porId.set(p.id, p);
}
const pacotes = [...porId.values()].sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

const textos = new Map(), semTexto = [];
for (const p of pacotes) {
  const pasta = dirname(p.manifest_path), l = readdirSync(pasta).filter(n => /^(licen[cs]e|copying|notice|unlicense)/i.test(n) && !/\.(rs|toml)$/.test(n));
  let achou = false;
  for (const n of l) { let t; try { t = readFileSync(join(pasta, n), 'utf8').replace(/\r/g, '').trim(); } catch { continue; } achou = true; textos.set(t, [...(textos.get(t) ?? []), `${p.name} ${p.version}`]); }
  if (!achou) semTexto.push(p.name);
}
const bloco = t => '````text\n' + t + '\n````\n';
const terceiros = readdirSync('src-tauri/pdfium/terceiros').sort().map(n => [`PDFium: ${n.replace(/\.(txt|md|ijg)$/, '').replace(/_/g, ' ')}`, 'src-tauri/pdfium/terceiros/' + n]);
const nativas = [['PDFium (empacotamento de Benoit Blanchon, versão 8179)', 'src-tauri/pdfium/LICENCA-PDFIUM.txt'], ...terceiros, ['Tesseract OCR 5.5.6 e os modelos de idioma tessdata_fast', 'src-tauri/tesseract/LICENCA-TESSERACT.txt'], ['Leptonica 1.87.0', 'src-tauri/tesseract/LICENCA-LEPTONICA.txt'], ['PaddleOCR (PP-OCRv5)', 'src-tauri/lupa/LICENCA-PADDLEOCR.txt'], ...readdirSync('src/fontes').filter(n => /OFL|LICEN/i.test(n)).map(n => [`Letra ${n.replace(/^OFL-|\.txt$/g, '')}`, 'src/fontes/' + n])];
let s = `# Licenças das peças usadas no Rato de Biblioteca\n\nO Rato utiliza componentes de código aberto, cada um sob a própria licença. O código-fonte de cada biblioteca da tabela está no endereço indicado.\n\nEste programa se baseia em parte no trabalho do Independent JPEG Group (this software is based in part on the work of the Independent JPEG Group).\n\nPartes deste programa são copyright © 1996-2026 The FreeType Project (www.freetype.org). Todos os direitos reservados. (Portions of this software are copyright © 1996-2026 The FreeType Project (www.freetype.org). All rights reserved.)\n\nA versão completa para Windows instala também o Microsoft Edge WebView2 Runtime, programa da Microsoft regido pelos termos de licença da Microsoft, que se atualiza e pode se comunicar com a Microsoft por conta própria, independentemente do Rato. No Mac, o Rato usa também o reconhecimento de texto do macOS (Vision), parte do sistema da Apple.\n\nO nome Rato de Biblioteca, o logotipo e os personagens (Ratinho, Disquete, Traça e Maître Gallus) não estão incluídos na licença MIT do Rato. Veja PERSONAGENS-E-MARCA.md.\n\n## Peças principais\n\n`;
for (const [n, f] of nativas) s += `### ${n}\n\n${bloco(readFileSync(f, 'utf8').replace(/\r/g, '').trim())}\n`;
s += `## Bibliotecas (${pacotes.length})\n\n| Biblioteca | Licença | Código-fonte |\n|---|---|---|\n` + pacotes.map(p => `| ${p.name} ${p.version} | ${p.license} | https://crates.io/crates/${p.name}/${p.version} |`).join('\n') + '\n\n## Textos das bibliotecas\n\n';
for (const [t, l] of textos) s += `### ${l.join(', ')}\n\n${bloco(t)}\n`;
if (semTexto.length) s += `### Bibliotecas sem arquivo de licença no próprio pacote\n\n${[...new Set(semTexto)].join(', ')}.\n\nEstas bibliotecas declaram a licença indicada na tabela acima (MIT, Apache 2.0 ou MPL 2.0), cujo texto integral já consta desta lista. O aviso de copyright de cada uma está no código-fonte, no endereço da tabela.\n`;
writeFileSync(saida, s);
console.log(`${qual}: ${nativas.length} peças principais, ${pacotes.length} bibliotecas, ${textos.size} textos, ${(s.length / 1e3).toFixed(0)} KB; sem arquivo de licença no pacote: ${semTexto.join(', ') || 'nenhuma'}`);
