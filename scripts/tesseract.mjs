// Prepara o leitor de texto: compila o Tesseract e a Leptonica (sem rede, sem formatos de imagem, sem nada além do
// necessário) e traz os dez idiomas. Só na hora de montar o app: quem usa já recebe tudo dentro do pacote.
// Versões e impressões digitais fixas; se não baterem, para. Precisa do cmake. Uso: node scripts/tesseract.mjs
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const FONTES = {
  leptonica: ['https://codeload.github.com/DanBloomberg/leptonica/tar.gz/refs/tags/1.87.0', 'leptonica-1.87.0', 'fa2b40c5caea96d1bb93a97486262aed8731b69ce25a84a6bf5d25323e33f631'],
  tesseract: ['https://codeload.github.com/tesseract-ocr/tesseract/tar.gz/refs/tags/5.5.6', 'tesseract-5.5.6', '0344a7f4dee60cb59aa3898537db71e704657e7ed5d1ab3d4abf21f15c8a6cdd']
};
const MODELOS = 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/87416418657359cb625c412a48b6e1d6d41c29bd/';
const IDIOMAS = {
  por: 'c4932b937207a9514b7514d518b931a99938c02a28a5a5a553f8599ed58b7deb',
  fra: 'ced037562e8c80c13122dece28dd477d399af80911a28791a66a63ac1e3445ca',
  eng: '7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2',
  spa: '6f2e04d02774a18f01bed44b1111f2cd7f3ba7ac9dc4373cd3f898a40ea6b464',
  ita: 'b8f89e1e785118dac4d51ae042c029a64edb5c3ee42ef73027a6d412748d8827',
  lat: '3859d8ba60404f4b79830622625bbc76fb4ee2808eac1ad360ffa77f0a533328',
  deu: '19d219bbb6672c869d20a9636c6816a81eb9a71796cb93ebe0cb1530e2cdb22d',
  frm: '3fe6eed7108136a85dbbf53baf23d9fb435afe1262323f5fba7711b6c6048728',
  grc: '57b735557eeb67503803cf9f99786dd0b62417931352601952a0b1a23b6c4759',
  ell: '4fba8a0b461038d51f1c20d043d4f2ac38c4e778f1b90830847f7bd8fa3ba726'
};

const destino = fileURLToPath(new URL('../src-tauri/tesseract/', import.meta.url)), idiomas = join(destino, 'idiomas'), marca = join(destino, 'versao.txt');
const receita = createHash('sha256').update(readFileSync(fileURLToPath(import.meta.url))).digest('hex');
if (existsSync(marca) && readFileSync(marca, 'utf8') === receita) { console.log('Tesseract e idiomas já estão aqui'); process.exit(0); }

async function baixa(url, soma, nome) {
  const r = await fetch(url); if (!r.ok) throw new Error(`${nome}: o servidor respondeu ${r.status}`);
  const dados = Buffer.from(await r.arrayBuffer()), achada = createHash('sha256').update(dados).digest('hex');
  if (achada !== soma) throw new Error(`Impressão digital diferente da esperada em ${nome}: ${achada}`);
  return dados;
}
const temp = mkdtempSync(join(tmpdir(), 'tesseract-')), win = process.platform === 'win32';
const roda = (...a) => execFileSync('cmake', a, { cwd: temp, stdio: ['ignore', process.env.DETALHES ? 'inherit' : 'ignore', 'inherit'] });
const COMUNS = ['-DCMAKE_BUILD_TYPE=Release', '-DBUILD_SHARED_LIBS=OFF', '-DSW_BUILD=OFF', '-DCMAKE_INSTALL_LIBDIR=lib', `-DCMAKE_INSTALL_PREFIX=${join(temp, 'pronto')}`, `-DCMAKE_PREFIX_PATH=${join(temp, 'pronto')}`,
  // No Windows, o C++ vai inteiro dentro do app, para não depender de componente que a pessoa pode não ter.
  ...(win ? ['-A', 'x64', '-DCMAKE_POLICY_DEFAULT_CMP0091=NEW', '-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded'] : ['-DCMAKE_OSX_DEPLOYMENT_TARGET=13.0', '-DCMAKE_OSX_ARCHITECTURES=arm64',
    // Sem isto, as mensagens internas levariam o caminho desta máquina.
    ...['C', 'CXX'].map(l => `-DCMAKE_${l}_FLAGS=-ffile-prefix-map=${realpathSync(temp)}/= -ffile-prefix-map=${temp}/=`)])];
const OPCOES = {
  leptonica: ['ZLIB', 'PNG', 'GIF', 'JPEG', 'TIFF', 'WEBP', 'OPENJPEG'].map(f => `-DENABLE_${f}=OFF`).concat('-DBUILD_PROG=OFF'),
  tesseract: ['-DBUILD_TRAINING_TOOLS=OFF', '-DBUILD_TESTS=OFF', '-DDISABLE_CURL=ON', '-DDISABLE_ARCHIVE=ON', '-DDISABLE_TIFF=ON', '-DGRAPHICS_DISABLED=ON', '-DDISABLED_LEGACY_ENGINE=ON', '-DOPENMP_BUILD=OFF', '-DENABLE_NATIVE=OFF', '-DINSTALL_CONFIGS=OFF', ...(win ? ['-DWIN32_MT_BUILD=ON'] : [])]
};
try {
  rmSync(destino, { recursive: true, force: true }); mkdirSync(idiomas, { recursive: true });
  const [fontes] = await Promise.all([
    Promise.all(Object.entries(FONTES).map(async ([n, [url, , soma]]) => [n, await baixa(url, soma, n)])),
    Promise.all(Object.entries(IDIOMAS).map(async ([k, soma]) => writeFileSync(join(idiomas, k + '.traineddata'), await baixa(MODELOS + k + '.traineddata', soma, k))))
  ]);
  for (const [n, dados] of fontes) {
    const pasta = FONTES[n][1]; writeFileSync(join(temp, n + '.tgz'), dados); execFileSync('tar', ['-xzf', n + '.tgz'], { cwd: temp });
    roda('-S', pasta, '-B', 'obra-' + n, ...COMUNS, ...OPCOES[n]);
    roda('--build', 'obra-' + n, '--config', 'Release', '--parallel', String(Math.max(1, availableParallelism() - 2)), '--target', 'install');
  }
  const lib = join(temp, 'pronto', 'lib');
  copyFileSync(join(lib, win ? 'leptonica-1.87.0.lib' : 'libleptonica.a'), join(destino, win ? 'leptonica.lib' : 'libleptonica.a'));
  copyFileSync(join(lib, win ? 'tesseract55.lib' : 'libtesseract.a'), join(destino, win ? 'tesseract.lib' : 'libtesseract.a'));
  copyFileSync(join(temp, FONTES.tesseract[1], 'tessdata', 'pdf.ttf'), join(destino, 'invisivel.ttf'));
  copyFileSync(join(temp, FONTES.tesseract[1], 'LICENSE'), join(destino, 'LICENCA-TESSERACT.txt'));
  copyFileSync(join(temp, FONTES.leptonica[1], 'leptonica-license.txt'), join(destino, 'LICENCA-LEPTONICA.txt'));
  writeFileSync(marca, receita);
} finally { rmSync(temp, { recursive: true, force: true }); }
console.log('Tesseract compilado, com ' + Object.keys(IDIOMAS).length + ' idiomas');
