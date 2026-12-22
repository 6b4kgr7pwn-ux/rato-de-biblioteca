// Desenha o ícone do app (1024 x 1024) a partir do ratinho em pixels de src/app.js. Sem dependências.
// Uso: node scripts/icone.mjs saida.png   e depois   npm run tauri icon saida.png
import { readFileSync, writeFileSync } from 'node:fs';
import { deflateSync, crc32 } from 'node:zlib';

const fonte = readFileSync(new URL('../src/app.js', import.meta.url), 'utf8');
const pega = nome => new Function('return ' + fonte.match(new RegExp(`const ${nome} = ([\\[{][\\s\\S]*?[\\]}]);`))[1])();
const COR = pega('COR'), RATO = pega('RATO');

const L = 1024, img = Buffer.alloc(L * L * 4);
const rgb = h => { const s = h.slice(1), x = s.length === 3 ? [...s].map(c => c + c).join('') : s; return [0, 2, 4].map(i => parseInt(x.slice(i, i + 2), 16)); };
const caixa = (x, y, w, h, cor) => { const c = rgb(cor); for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) img.set([...c, 255], (j * L + i) * 4); };

// Placa prateada em relevo, com o fundo verde-azulado reticulado da mesa. A margem segue o costume do macOS.
const M = 100, T = L - 2 * M;
caixa(M, M, T, T, '#14161c'); caixa(M + 8, M + 8, T - 16, T - 16, '#80858f');
caixa(M + 8, M + 8, T - 32, T - 32, '#f7f8fa'); caixa(M + 32, M + 32, T - 64, T - 64, '#cdd0d5');
const F = M + 48, D = T - 96; caixa(F, F, D, D, '#0a7c7a');
for (let y = 0; y < D; y += 14) for (let x = 0; x < D; x += 14) if ((x / 14 + y / 14) % 2) caixa(F + x, F + y, Math.min(14, D - x), Math.min(14, D - y), '#086b69');

// O rato, com o branco dos olhos por baixo, como na tela.
const P = 28, X = (L - 24 * P) / 2, Y = Math.round((L - RATO.length * P) / 2);
for (const [x, y] of [[6, 9], [15, 9]]) caixa(X + x * P, Y + y * P, 3 * P, 3 * P, '#fff');
RATO.forEach((l, y) => [...l].forEach((c, x) => COR[c] && caixa(X + x * P, Y + y * P, P, P, COR[c])));

const linhas = Buffer.alloc(L * (L * 4 + 1));
for (let y = 0; y < L; y++) img.copy(linhas, y * (L * 4 + 1) + 1, y * L * 4, (y + 1) * L * 4);
const bloco = (t, d) => { const b = Buffer.concat([Buffer.from(t), d]), r = Buffer.alloc(12 + d.length); r.writeUInt32BE(d.length); b.copy(r, 4); r.writeUInt32BE(crc32(b), 8 + d.length); return r; };
const cab = Buffer.alloc(13); cab.writeUInt32BE(L, 0); cab.writeUInt32BE(L, 4); cab.set([8, 6, 0, 0, 0], 8);
writeFileSync(process.argv[2], Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), bloco('IHDR', cab), bloco('IDAT', deflateSync(linhas)), bloco('IEND', Buffer.alloc(0))]));
