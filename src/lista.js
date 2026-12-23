/* A lista de PDFs. É uma só: o que entra numa aba aparece na outra. */
import { $, avisa, pergunta, plural } from './comum.js';
import { chama } from './ponte.js';

export const arqs = [];
/** Avisa as abas de que a lista mudou. `novos` são os que acabaram de entrar. */
export const mudou = (novos = []) => document.dispatchEvent(new CustomEvent('lista', { detail: novos }));
export const listar = l => l.length < 2 ? l.join('') : l.slice(0, -1).join(', ') + ' e ' + l.at(-1);

/** `original` é o nome de onde saem as sugestões. A cópia feita pelo OCR aproveita a ficha do arquivo de que veio. */
function novo(n, de) { return { ...n, original: de?.original ?? n.arquivo, tipo: de?.tipo ?? 'livro', f: { ...de?.f }, pag: 1, hist: [], vizinhos: [], det: null, de }; }

export function entraCopia(n, de) {
  const a = novo(n, de), i = arqs.indexOf(de);
  arqs.splice(i < 0 ? arqs.length : i + 1, 0, a); mudou();
  return a;
}
export function sai(a) { const i = arqs.indexOf(a); if (i < 0) return; arqs.splice(i, 1); chama('tirar', { id: a.id }).catch(() => {}); mudou(); }

export async function receber(r) {
  const novos = r.novos.map(n => novo(n));
  if (novos.length) { arqs.push(...novos); mudou(novos); }
  if (r.em_subpastas) {
    const v = await pergunta('Incluir as subpastas?', `<p>Há mais ${plural(r.em_subpastas, 'PDF', 'PDFs')} em subpastas.</p>`, [['Não incluir', 'nao'], ['Incluir', 'sim', true]]);
    return receber(await chama('subpastas', { incluir: v === 'sim' }));
  }
  const fora = [];
  if (r.cheia) fora.push('a lista chegou ao máximo de 2.000 arquivos, e o resto ficou de fora');
  if (r.outros) fora.push(plural(r.outros, 'arquivo não é PDF e ficou de fora', 'arquivos não são PDF e ficaram de fora'));
  if (r.repetidos) fora.push(plural(r.repetidos, 'já estava na lista', 'já estavam na lista'));
  if (fora.length) avisa('Nem tudo entrou', listar(fora).replace(/^./, c => c.toUpperCase()) + '.');
}

async function escolher(pasta) { try { await receber(await chama('escolher', { pasta })); } catch (e) { avisa('Não deu certo', e.texto); } }
for (const id of ['escolher', 'juntar', 'escolherOcr', 'juntarOcr']) $(id).onclick = () => escolher(false);
for (const id of ['escolherPasta', 'escolherPastaOcr']) $(id).onclick = () => escolher(true);
