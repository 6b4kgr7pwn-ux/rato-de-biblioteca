// Monta os dois instaladores do Windows. Só roda em Windows (GitHub Actions). Uso: node scripts/instaladores-windows.mjs
// - completo: leva o WebView2, a peça do Windows que desenha a tela, e por isso instala sem internet em qualquer computador;
// - leve: para quem já tem o WebView2, como todo Windows 11. Se faltar, ele avisa e não instala.
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = fileURLToPath(new URL('..', import.meta.url)), saida = join(raiz, 'src-tauri/target/release/bundle/nsis'), versao = /^version = "(.+)"/m.exec(readFileSync(join(raiz, 'src-tauri/Cargo.toml'), 'utf8'))[1];
const tauri = (...a) => { const r = spawnSync(process.execPath, [join(raiz, 'scripts/tauri.mjs'), ...a], { stdio: 'inherit' }); if (r.status) process.exit(r.status); };
rmSync(saida, { recursive: true, force: true }); mkdirSync(saida, { recursive: true });

tauri('build', '--no-bundle');
for (const [qual, ...opcoes] of [['leve', '--config', 'src-tauri/tauri.sem-webview.conf.json'], ['completo']]) {
  tauri('bundle', '--bundles', 'nsis', ...opcoes);
  const feito = readdirSync(saida).find(n => n.endsWith('-setup.exe')), nome = `Rato-de-Biblioteca_${versao}_Windows_${qual}.exe`;
  renameSync(join(saida, feito), join(saida, nome));
  console.log(`${nome}: ${(statSync(join(saida, nome)).size / 1e6).toFixed(1)} MB`);
}
