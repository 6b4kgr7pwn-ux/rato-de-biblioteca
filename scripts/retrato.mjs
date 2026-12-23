// Impressão digital de cada PDF de uma pasta, para provar que renomear e desfazer não mudam nem perdem nenhum.
import { createHash } from 'node:crypto';
import { chmodSync, closeSync, copyFileSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
export const retrato = pasta => new Map(readdirSync(pasta).sort().map(n => [n.normalize('NFC'), createHash('sha256').update(readFileSync(join(pasta, n))).digest('hex')]));
/** Fichas e nomes gravados uma vez, para o Mac e o Windows terem de dar o mesmo resultado (scripts/nomes-iguais.mjs). */
export const IGUAIS = JSON.parse(readFileSync(new URL('../tests/nomes-iguais.json', import.meta.url), 'utf8'));
const conteudos = r => [...r.values()].sort().join();
/** Depois de renomear: os mesmos conteúdos, todos com nome novo e igual ao que a tela mostra. */
export function conferirNovos(antes, depois, tela, confere) {
  const nomes = [...depois.keys()];
  confere(depois.size === 20 && conteudos(antes) === conteudos(depois), 'os 20 arquivos continuam na pasta, com o conteúdo intacto');
  confere(nomes.every(n => !antes.has(n)) && JSON.stringify(nomes) === JSON.stringify(tela.map(n => n.normalize('NFC')).sort()), 'os 20 têm o nome novo que a tela mostra');
  const esperados = [...IGUAIS.vinte].sort(), diferentes = nomes.filter(n => !esperados.includes(n));
  confere(JSON.stringify([...nomes].sort()) === JSON.stringify(esperados), 'os 20 nomes no disco são os mesmos no Mac e no Windows' + (diferentes.length ? ': ' + JSON.stringify([...nomes].sort()) : ''));
  confere(nomes.includes('BIGODES, Clara; TOCA, Miguel. A posse - do “queijo”, 2003 (2).pdf'), 'nome repetido recebeu “(2)”');
  confere(nomes.includes('Carteira de identidade.pdf'), 'tipo “Outro” com um campo só');
  confere(nomes.every(n => !/["*:<>?\/\\|]/.test(n)), 'nenhum caractere proibido');
}
const FOTOS = { 'Página fotografada.pdf': 'digitalizado.pdf', 'Carteira fotografada.pdf': 'carteira-inventada.pdf' };
const modelo = n => new URL('../tests/' + FOTOS[n], import.meta.url);
/** Os PDFs fotografados (um bom e um difícil, que precisa do segundo leitor), numa pasta só deles. */
export function fotografados(pasta) { mkdirSync(pasta); return Object.keys(FOTOS).map(n => { const c = join(pasta, n); copyFileSync(modelo(n), c); return c; }); }
export function conferirOcr(fotos, pessoal, confere) {
  const temp = join(pessoal, 'Rato de Biblioteca', 'Temporários');
  for (const foto of fotos) {
    const n = basename(foto), original = readFileSync(modelo(n)), copia = foto.replace('.pdf', ' (OCR).pdf');
    confere(readFileSync(foto).equals(original), n + ': o original ficou intacto');
    confere(existsSync(copia) && readFileSync(copia).subarray(0, original.length).equals(original) && readFileSync(copia).length < original.length * 1.5, n + ': a cópia “(OCR)” está ao lado, com as imagens originais');
  }
  const foto = fotos[0], leve = foto.replace('.pdf', ' (compactado).pdf'), md = foto.replace('.pdf', ' (OCR).md');
  confere(existsSync(leve) && readFileSync(leve).length < readFileSync(foto).length, 'a cópia “(compactado)” está ao lado e é menor: ' + (existsSync(leve) ? `${readFileSync(foto).length} para ${readFileSync(leve).length} bytes` : 'não existe'));
  confere(existsSync(md) && /\*\[página 1\]\*/.test(readFileSync(md, 'utf8')) && /Ulpiano Roedor/.test(readFileSync(md, 'utf8')) && !existsSync(foto.replace('.pdf', '.md')), 'o .md está ao lado da cópia com texto, e só dela');
  confere(!existsSync(temp) || !readdirSync(temp).some(n => !n.startsWith('janela-')), 'nada ficou em Temporários');
}
export function conferirVolta(antes, depois, confere) { confere(JSON.stringify([...antes]) === JSON.stringify([...depois]), 'os 20 nomes antigos voltaram, com o conteúdo intacto'); }
const temporarios = pessoal => join(pessoal, 'Rato de Biblioteca', 'Temporários');
/** Como se o app tivesse caído no meio de uma tarefa. Ele tem de limpar isto ao abrir. */
export function sobrasDeQueda(pessoal) { const t = join(temporarios(pessoal), 'queda'); mkdirSync(t, { recursive: true }); writeFileSync(join(t, 'velho.pdf'), 'x'); return () => !existsSync(t); }
/** Um arquivo solto e outro preso, que o app não consegue apagar. Devolve como soltar. */
export function prende(pessoal) {
  const t = temporarios(pessoal), pasta = join(t, 'preso'), b = join(pasta, 'b.pdf');
  mkdirSync(pasta, { recursive: true }); writeFileSync(join(t, 'a.pdf'), 'x'.repeat(5000)); writeFileSync(b, 'x');
  if (process.platform !== 'win32') { chmodSync(pasta, 0o555); return () => chmodSync(pasta, 0o755); }
  const EXCLUSIVO = 0x10000000, aberto = openSync(b, EXCLUSIVO | 2); return () => closeSync(aberto);
}
