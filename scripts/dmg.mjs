// Monta o app e o arquivo de instalação do Mac (.dmg). Uso: npm run dmg     (--sem-montar aproveita o app já montado)
//
// Dois caminhos:
// - sem certificado da Apple (o de hoje): assinatura local, e o .dmg leva junto "Se o Mac bloquear", com o passo a passo;
// - com certificado: APPLE_SIGNING_IDENTITY="Developer ID Application: …" e a chave da Apple nas variáveis que o Tauri usa
//   (APPLE_API_ISSUER, APPLE_API_KEY e APPLE_API_KEY_PATH). O app sai assinado e notarizado, e a explicação não é mais precisa.
//
// O Tauri também faz .dmg, mas arruma a janela dando ordens ao Finder, o que pede licença à pessoa. Aqui a arrumação é escrita
// direto no arquivo .DS_Store do instalador.
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = fileURLToPath(new URL('..', import.meta.url)), casa = join(raiz, 'src-tauri'), NOME = 'Rato de Biblioteca', AVISO = 'Se o Mac bloquear.rtf';
const certificado = process.env.APPLE_SIGNING_IDENTITY, versao = /^version = "(.+)"/m.exec(readFileSync(join(casa, 'Cargo.toml'), 'utf8'))[1];
const roda = (p, a, o) => execFileSync(p, a, { encoding: 'utf8', stdio: ['pipe', 'pipe', 'inherit'], ...o });
const app = join(casa, 'target/release/bundle/macos', NOME + '.app'), pasta = join(casa, 'target/release/bundle/dmg'), saida = join(pasta, `Rato-de-Biblioteca_${versao}_Mac.dmg`);

if (!process.argv.includes('--sem-montar')) {
  const r = spawnSync(process.execPath, [join(raiz, 'scripts/tauri.mjs'), 'build', '--bundles', 'app'], { stdio: 'inherit' });
  if (r.status) process.exit(r.status);
}
roda('codesign', ['--verify', '--deep', '--strict', app]);

// ---- A arrumação da janela, no formato do .DS_Store: uma folha só, com um registro por ajuste ----
const n4 = (...v) => { const b = Buffer.alloc(4 * v.length); v.forEach((x, i) => b.writeUInt32BE(x >>> 0, 4 * i)); return b; };
const plist = corpo => execFileSync('plutil', ['-convert', 'binary1', '-o', '-', '-'], { input: `<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>${corpo}</dict></plist>` });
const chave = (k, v) => `<key>${k}</key>` + (typeof v === 'boolean' ? `<${v}/>` : typeof v === 'number' ? `<real>${v}</real>` : Buffer.isBuffer(v) ? `<data>${v.toString('base64')}</data>` : `<string>${v}</string>`);
const dic = o => plist(Object.entries(o).map(([k, v]) => chave(k, v)).join(''));
function registro(arquivo, codigo, tipo, valor) {
  const nome = Buffer.from(arquivo, 'utf16le').swap16();
  return Buffer.concat([n4(arquivo.length), nome, Buffer.from(codigo + tipo, 'latin1'), tipo === 'blob' ? Buffer.concat([n4(valor.length), valor]) : valor]);
}
function dsStore(registros) { // já em ordem alfabética de arquivo e de código
  const PAGINA = 4096, folha = Buffer.concat([n4(0, registros.length), ...registros]);
  if (folha.length > PAGINA) throw new Error('A arrumação da janela não coube em uma folha');
  const b = Buffer.alloc(4 + 2 * PAGINA); // as posições contam a partir do quarto byte
  n4(1).copy(b, 0); b.write('Bud1', 4, 'latin1'); n4(2048, 2048, 2048).copy(b, 8);
  n4(2, 0, registros.length, 1, PAGINA).copy(b, 4 + 32); // cabeçalho da árvore
  const enderecos = Buffer.alloc(1024); n4(2048 | 11, 32 | 5, PAGINA | 12).copy(enderecos);
  const livres = Array.from({ length: 32 }, (_, k) => (k >= 6 && k <= 10) || (k >= 13 && k <= 30) ? n4(1, 2 ** k) : n4(0));
  Buffer.concat([n4(3, 0), enderecos, n4(1), Buffer.from('\x04DSDB', 'latin1'), n4(1), ...livres]).copy(b, 4 + 2048);
  folha.copy(b, 4 + PAGINA);
  return b;
}
const lugar = (x, y) => Buffer.concat([n4(x, y), Buffer.from('ffffffffffff0000', 'hex')]);
// O Finder acha a imagem de fundo por um atalho no formato antigo do Mac, que só o próprio sistema sabe escrever.
const atalho = arquivo => Buffer.from(roda('/usr/bin/python3', ['-I', '-c', `
import ctypes as c, sys
s = c.CDLL('/System/Library/Frameworks/CoreServices.framework/CoreServices')
s.GetAliasSize.restype = c.c_long; s.GetAliasSize.argtypes = [c.c_void_p]
s.FSNewAlias.argtypes = [c.c_void_p, c.c_void_p, c.c_void_p]; s.FSPathMakeRef.argtypes = [c.c_char_p, c.c_void_p, c.c_void_p]
ref = (c.c_byte * 80)(); alias = c.c_void_p()
assert s.FSPathMakeRef(sys.argv[1].encode(), ref, None) == 0
assert s.FSNewAlias(None, ref, c.byref(alias)) == 0
print(c.string_at(c.cast(alias, c.POINTER(c.c_void_p))[0], s.GetAliasSize(alias)).hex())`, arquivo]).trim(), 'hex');

const AJUDA = `<html><meta charset="utf-8"><body style="font:15px Helvetica"><p style="font-size:20px"><b>Se o Mac bloquear o Rato de Biblioteca</b></p>
<p>Na primeira vez, o Mac pode avisar que “O Item ${NOME} Não Foi Aberto”. Isso acontece porque o app é gratuito e ainda não tem o registro pago da Apple. Basta autorizar uma vez.</p>
<p><b>1.</b> Arraste o rato para a pasta Aplicativos e abra o app por lá.</p>
<p><b>2.</b> No aviso, clique em <b>OK</b>. Não clique em “Mover para o Lixo”.</p>
<p><b>3.</b> Abra o menu Apple, no canto superior esquerdo da tela, e escolha <b>Ajustes do Sistema</b>.</p>
<p><b>4.</b> Clique em <b>Privacidade e Segurança</b> e desça até o fim da página.</p>
<p><b>5.</b> Ao lado da frase “O app ${NOME} foi bloqueado para proteger o Mac”, clique em <b>Abrir Mesmo Assim</b>. O botão só aparece depois do passo 1 e some depois de cerca de uma hora.</p>
<p><b>6.</b> Confirme em <b>Abrir Mesmo Assim</b> e digite a senha do Mac. Das próximas vezes, o app abre direto.</p>
<p>Precisa de um Mac com chip Apple (M1 ou mais novo) e macOS 13 ou mais novo. O app não usa a internet.</p></body></html>`;

const temp = mkdtempSync(join(tmpdir(), 'rato-dmg-')), rascunho = join(temp, 'rascunho.dmg'), volume = join(temp, 'volume');
let montado = false;
try {
  const conteudo = join(temp, 'conteudo'); mkdirSync(join(conteudo, '.fundo'), { recursive: true }); mkdirSync(volume); mkdirSync(pasta, { recursive: true });
  cpSync(app, join(conteudo, NOME + '.app'), { recursive: true, verbatimSymlinks: true, preserveTimestamps: true });
  symlinkSync('/Applications', join(conteudo, 'Aplicativos'));
  copyFileSync(join(casa, 'instalador/fundo.tiff'), join(conteudo, '.fundo/fundo.tiff'));
  copyFileSync(join(casa, 'icons/icon.icns'), join(conteudo, '.VolumeIcon.icns'));
  if (!certificado) writeFileSync(join(conteudo, AVISO), execFileSync('textutil', ['-convert', 'rtf', '-format', 'html', '-stdin', '-stdout'], { input: AJUDA }));
  roda('hdiutil', ['create', '-quiet', '-srcfolder', conteudo, '-volname', NOME, '-fs', 'HFS+', '-format', 'UDRW', '-size', '120m', rascunho]);
  roda('hdiutil', ['attach', '-quiet', '-nobrowse', '-noautoopen', '-mountpoint', volume, rascunho]); montado = true;
  // Sobra espaço embaixo para a barra de caminho, que algumas pessoas deixam ligada no Finder.
  const altura = certificado ? 330 : 428;
  writeFileSync(join(volume, '.DS_Store'), dsStore([
    registro('.', 'bwsp', 'blob', dic({ ShowStatusBar: false, ShowToolbar: false, ShowTabView: false, ShowPathbar: false, ShowSidebar: false, ContainerShowSidebar: false, WindowBounds: `{{220, 160}, {640, ${altura}}}` })),
    registro('.', 'icvp', 'blob', dic({ viewOptionsVersion: 1, backgroundType: 2, backgroundImageAlias: atalho(join(volume, '.fundo/fundo.tiff')), backgroundColorRed: 1, backgroundColorGreen: 1, backgroundColorBlue: 1,
      gridOffsetX: 0, gridOffsetY: 0, gridSpacing: 100, arrangeBy: 'none', showIconPreview: true, showItemInfo: false, labelOnBottom: true, textSize: 13, iconSize: 96, scrollPositionX: 0, scrollPositionY: 0 })),
    registro('.', 'vSrn', 'long', n4(1)),
    registro('Aplicativos', 'Iloc', 'blob', lugar(470, 139)),
    registro(NOME + '.app', 'Iloc', 'blob', lugar(170, 139)),
    ...(certificado ? [] : [registro(AVISO, 'Iloc', 'blob', lugar(320, 268))])
  ]));
  roda('xattr', ['-wx', 'com.apple.FinderInfo', '0000000000000000' + '0400' + '0'.repeat(44), volume]); // o volume usa o ícone do app
  rmSync(join(volume, '.fseventsd'), { recursive: true, force: true });
  roda('hdiutil', ['detach', '-quiet', volume]); montado = false;
  rmSync(saida, { force: true });
  roda('hdiutil', ['convert', '-quiet', rascunho, '-format', 'ULMO', '-o', saida]);
  if (certificado) roda('codesign', ['--sign', certificado, '--timestamp', saida]);
  roda('hdiutil', ['verify', '-quiet', saida]);
} finally {
  if (montado) spawnSync('hdiutil', ['detach', '-force', volume]);
  if (existsSync(temp)) rmSync(temp, { recursive: true, force: true });
}
console.log(`${saida}\n${(statSync(saida).size / 1e6).toFixed(1)} MB, assinatura ${certificado ? 'da Apple: ' + certificado : 'local'}`);
