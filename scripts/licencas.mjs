// Regra 7: só licenças permissivas entre as bibliotecas que entram no app. Falha se aparecer outra.
import { execFileSync } from 'node:child_process';

const ACEITAS = new Set(['MIT', 'MIT-0', 'Apache-2.0', 'Apache-2.0 WITH LLVM-exception', 'BSD-1-Clause', 'BSD-2-Clause', 'BSD-3-Clause', 'MPL-2.0', 'ISC', 'Zlib', '0BSD', 'BSL-1.0', 'CC0-1.0', 'Unlicense', 'Unicode-3.0', 'Unicode-DFS-2016', 'IJG']);
const serve = l => { // "A OR B" basta uma; "A AND B" exige todas
  const s = l.replace(/\//g, ' OR ').trim();
  const topo = sep => { const r = []; let n = 0, i = 0; for (let j = 0; j < s.length; j++) { if (s[j] === '(') n++; if (s[j] === ')') n--; if (!n && s.startsWith(sep, j)) { r.push(s.slice(i, j)); i = j + sep.length; } } return [...r, s.slice(i)]; };
  const e = topo(' AND '); if (e.length > 1) return e.every(serve);
  const o = topo(' OR '); if (o.length > 1) return o.some(serve);
  return s.startsWith('(') ? serve(s.slice(1, -1)) : ACEITAS.has(s);
};
let ruins = 0;
for (const alvo of ['aarch64-apple-darwin', 'x86_64-pc-windows-msvc']) {
  const d = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', alvo, '--manifest-path', 'src-tauri/Cargo.toml'], { maxBuffer: 1 << 28 }));
  const usados = new Set(d.resolve.nodes.map(n => n.id)), pacotes = d.packages.filter(p => usados.has(p.id));
  for (const p of pacotes) if (!p.license || !serve(p.license)) { ruins++; console.error(`Licença a conferir: ${p.name} ${p.version}: ${p.license}`); }
  console.log(`${alvo}: ${pacotes.length} bibliotecas conferidas`);
}
process.exit(ruins ? 1 : 0);
