// Chama o Tauri. É o que `npm run tauri` executa. Só na montagem final, acrescenta duas coisas:
// 1. troca por nomes neutros os caminhos desta máquina que o Rust grava nas mensagens internas do programa;
// 2. no Mac, sem certificado da Apple, junta a licença que a assinatura local precisa para carregar o leitor de PDF.
import { spawnSync } from 'node:child_process';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = dirname(dirname(fileURLToPath(import.meta.url))), pedidos = process.argv.slice(2), env = { ...process.env };
if (['build', 'bundle'].includes(pedidos[0])) {
  if (!pedidos.includes('--debug')) {
    // Quando dois caminhos servem, vale o último.
    const cargo = env.CARGO_HOME || join(homedir(), '.cargo');
    env.CARGO_ENCODED_RUSTFLAGS = [[homedir(), 'pessoal'], [join(cargo, 'registry', 'src'), 'crates'], [raiz, 'rato']].map(([de, para]) => `--remap-path-prefix=${de}=${para}`).join('\x1f');
  }
  if (process.platform === 'darwin' && !env.APPLE_SIGNING_IDENTITY) pedidos.push('--config', JSON.stringify({ bundle: { macOS: { entitlements: 'assinatura-local.plist' } } }));
}
const tauri = join(raiz, 'node_modules', '@tauri-apps', 'cli', 'tauri.js');
process.exit(spawnSync(process.execPath, [tauri, ...pedidos], { stdio: 'inherit', env, cwd: raiz }).status ?? 1);
