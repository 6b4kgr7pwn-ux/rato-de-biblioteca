// Confere o arquivo de instalação do Mac como se fosse em outro computador: monta o .dmg, copia o app para uma pasta provisória e
// o abre com uma pasta pessoal vazia, sem as variáveis desta conta e proibido de ler o Homebrew e a pasta pessoal de quem montou.
// Uso: node scripts/conferir-dmg.mjs [arquivo.dmg]
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, readlinkSync, realpathSync, rmSync } from 'node:fs';
import { homedir, tmpdir, userInfo } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const pasta = fileURLToPath(new URL('../src-tauri/target/release/bundle/dmg/', import.meta.url));
const dmg = process.argv[2] || join(pasta, readdirSync(pasta).find(n => n.endsWith('.dmg')));
const temp = realpathSync(mkdtempSync(join(tmpdir(), 'rato-conferir-'))), volume = join(temp, 'volume'), casa = join(temp, 'pessoa'), destino = join(temp, 'Aplicativos');
const espera = ms => new Promise(r => setTimeout(r, ms));
const diz = (p, ...a) => { const r = spawnSync(p, a, { encoding: 'utf8', maxBuffer: 1 << 28 }); return { ok: r.status === 0, texto: r.stdout + r.stderr }; };
let falhas = 0; const confere = (ok, o) => { if (!ok) falhas++; console.log((ok ? 'ok     ' : 'FALHOU ') + o); };

for (const p of [volume, casa, destino]) mkdirSync(p);
execFileSync('hdiutil', ['attach', '-quiet', '-nobrowse', '-noautoopen', '-readonly', '-mountpoint', volume, dmg]);
let processo;
try {
  const nome = readdirSync(volume).find(n => n.endsWith('.app')), app = join(destino, nome);
  confere(readlinkSync(join(volume, 'Aplicativos')) === '/Applications', 'o atalho leva à pasta Aplicativos');
  confere(existsSync(join(volume, '.DS_Store')) && existsSync(join(volume, '.fundo/fundo.tiff')), 'a janela vem arrumada');
  execFileSync('ditto', [join(volume, nome), app]);
  confere(diz('codesign', '--verify', '--deep', '--strict', app).ok, 'a assinatura continua inteira depois de instalar');
  const dados = diz('codesign', '-dvv', app).texto;
  confere(/flags=\S*runtime/.test(dados), 'a proteção do macOS (hardened runtime) está ligada');
  const programas = [join(app, 'Contents/MacOS', readdirSync(join(app, 'Contents/MacOS'))[0]), ...readdirSync(join(app, 'Contents/Frameworks')).map(n => join(app, 'Contents/Frameworks', n))];
  const fora = programas.flatMap(p => diz('otool', '-L', p).texto.split('\n').slice(1).map(l => l.trim().split(' ')[0])).filter(l => l && !/^(\/System\/|\/usr\/lib\/|@rpath\/libpdfium\.dylib$)/.test(l));
  confere(!fora.length, 'só depende do macOS e do que vai dentro dele ' + fora.join(' '));
  // O PDFium traz o caminho da máquina pública que o compilou (/Users/runner), e isso não identifica ninguém.
  // Na máquina do GitHub a conta se chama "runner", que também não identifica ninguém.
  const conta = userInfo().username === 'runner' ? '' : '|' + userInfo().username;
  const eu = new RegExp(`/Users/(?!runner/)|/private/var/folders|/opt/homebrew${conta}`, 'gi');
  const rastros = diz('find', app, '-type', 'f').texto.trim().split('\n').flatMap(f => (readFileSync(f, 'latin1').match(eu) || []).map(m => f.split('/').pop() + ': ' + m));
  confere(!rastros.length, 'não leva o nome nem os caminhos de quem montou ' + [...new Set(rastros)].slice(0, 5).join(' | '));

  const regras = `(version 1)(allow default)(deny file-read* file-write* (subpath "/opt/homebrew") (subpath "/usr/local") (subpath "${homedir()}"))`;
  confere(!diz('sandbox-exec', '-p', regras, '/bin/ls', homedir()).ok, 'a pasta pessoal desta conta está mesmo fora de alcance no teste');
  processo = spawn('sandbox-exec', ['-p', regras, programas[0]], { env: { HOME: casa, CFFIXED_USER_HOME: casa, PATH: '/usr/bin:/bin', TMPDIR: temp + '/', LANG: 'pt_BR.UTF-8' }, cwd: '/', stdio: ['ignore', 'pipe', 'pipe'] });
  let falas = ''; for (const s of [processo.stdout, processo.stderr]) s.on('data', d => { falas += d; });
  await espera(12000);
  confere(processo.exitCode === null && processo.signalCode === null, 'abriu e continua aberto ' + falas.slice(0, 400));
  const abertos = diz('lsof', '-p', String(processo.pid), '-Fn').texto.split('\n').filter(l => /^n\//.test(l)).map(l => l.slice(1));
  const estranhos = abertos.filter(a => /\/(opt|usr\/local)\//.test(a) || a.startsWith(homedir()));
  confere(!estranhos.length, `nenhum dos ${abertos.length} arquivos em uso vem do Homebrew ou desta conta ${estranhos.slice(0, 3).join(' ')}`);
  processo.kill(); await espera(1500);
  const criados = diz('find', casa, '-type', 'f').texto.trim();
  confere(!criados, 'só abrir e fechar não deixa nenhum arquivo na conta ' + criados);
  const selo = diz('spctl', '--assess', '--type', 'execute', '-vv', app);
  console.log('       Para o macOS, baixado da internet: ' + (selo.ok ? 'abre direto' : 'pede autorização na primeira vez') + ' (' + selo.texto.trim().split('\n').slice(0, 2).map(l => l.split(': ').pop()).join('; ') + ')');
} finally {
  if (processo?.exitCode === null) processo.kill();
  spawnSync('hdiutil', ['detach', '-quiet', '-force', volume]);
  rmSync(temp, { recursive: true, force: true });
}
console.log(falhas ? `${falhas} problema(s)` : 'Instalador do Mac aprovado'); process.exit(falhas ? 1 : 0);
