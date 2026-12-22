// Impressão digital de cada PDF de uma pasta, para provar que renomear e desfazer não mudam nem perdem nenhum.
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
export const retrato = pasta => new Map(readdirSync(pasta).sort().map(n => [n.normalize('NFC'), createHash('sha256').update(readFileSync(join(pasta, n))).digest('hex')]));
const conteudos = r => [...r.values()].sort().join();
/** Depois de renomear: os mesmos conteúdos, todos com nome novo e igual ao que a tela mostra. */
export function conferirNovos(antes, depois, tela, confere) {
  const nomes = [...depois.keys()];
  confere(depois.size === 20 && conteudos(antes) === conteudos(depois), 'os 20 arquivos continuam na pasta, com o conteúdo intacto');
  confere(nomes.every(n => !antes.has(n)) && JSON.stringify(nomes) === JSON.stringify(tela.map(n => n.normalize('NFC')).sort()), 'os 20 têm o nome novo que a tela mostra');
  confere(nomes.includes('BIGODES, Clara; TOCA, Miguel. A posse - do “queijo”, 2003 (2).pdf'), 'nome repetido recebeu “(2)”');
  confere(nomes.includes('Carteira de identidade.pdf'), 'tipo “Outro” com um campo só');
  confere(nomes.every(n => !/["*:<>?\/\\|]/.test(n)), 'nenhum caractere proibido');
}
export function conferirVolta(antes, depois, confere) { confere(JSON.stringify([...antes]) === JSON.stringify([...depois]), 'os 20 nomes antigos voltaram, com o conteúdo intacto'); }
