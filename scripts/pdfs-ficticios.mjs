// Cria 20 PDFs inventados, com folha de rosto de verdade, para testar o app e para as imagens de divulgação.
// Nada disto vai dentro do app. Uso: node scripts/pdfs-ficticios.mjs pasta-de-saida
import { createHash } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const win = t => Buffer.from([...t.normalize('NFC')].map(c => ({ '–': 150, '—': 151, '“': 147, '”': 148, '’': 146, '…': 133 })[c] ?? (c.charCodeAt(0) < 256 ? c.charCodeAt(0) : 63)));
const utf16 = t => { const b = Buffer.from('\ufeff' + t, 'utf16le').swap16(); return b; };
const rc4 = (chave, dados) => { const s = [...Array(256).keys()]; let j = 0; for (let i = 0; i < 256; i++) { j = (j + s[i] + chave[i % chave.length]) & 255; [s[i], s[j]] = [s[j], s[i]]; } let i = 0; j = 0; return Buffer.from(dados.map(b => { i = (i + 1) & 255; j = (j + s[i]) & 255; [s[i], s[j]] = [s[j], s[i]]; return b ^ s[(s[i] + s[j]) & 255]; })); };
const md5 = (...p) => createHash('md5').update(Buffer.concat(p)).digest();
const RECHEIO = Buffer.from('28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A', 'hex');

/** Cada linha: [texto, fonte (R romano, I itálico, B negrito), tamanho, altura na página, 'e' para alinhar à esquerda] */
export function pdf(paginas, { titulo = '', autor = '', senha, girada } = {}) {
  const larga = (t, n) => [...t].reduce((s, c) => s + ('iljtfI.,;:!|\'() '.includes(c) ? .28 : 'mwMW'.includes(c) ? .8 : /\p{Lu}/u.test(c) ? .68 : .47), 0) * n;
  const id = createHash('md5').update(titulo + autor + paginas.length).digest(); let chave = null, cifra = '';
  if (senha) {
    const enche = Buffer.concat([win(senha), RECHEIO]).subarray(0, 32), O = rc4(md5(enche).subarray(0, 5), RECHEIO), P = Buffer.alloc(4); P.writeInt32LE(-44);
    chave = md5(enche, O, P, id).subarray(0, 5); cifra = `/Encrypt<</Filter/Standard/V 1/R 2/P -44/O<${O.toString('hex')}>/U<${rc4(chave, RECHEIO).toString('hex')}>>>`;
  }
  const seguro = (n, b) => chave ? rc4(md5(chave, Buffer.from([n & 255, n >> 8, 0, 0, 0])).subarray(0, 10), b) : b;
  const obj = ['<</Type/Catalog/Pages 2 0 R>>', `<</Type/Pages/Count ${paginas.length}/Kids[${paginas.map((_, i) => `${7 + 2 * i} 0 R`).join(' ')}]>>`,
    ...['Times-Roman', 'Times-Italic', 'Times-Bold'].map(f => `<</Type/Font/Subtype/Type1/BaseFont/${f}/Encoding/WinAnsiEncoding>>`),
    `<<${titulo ? `/Title<${seguro(6, utf16(titulo)).toString('hex')}>` : ''}${autor ? `/Author<${seguro(6, utf16(autor)).toString('hex')}>` : ''}>>`].map(t => Buffer.from(t));
  paginas.forEach((linhas, i) => {
    const c = Buffer.concat(linhas.map(l => {
      if (typeof l === 'string') return Buffer.from(l + '\n'); // desenho, sem texto
      const [t, f, n, y, lado] = l, x = lado ? 78 : (595 - larga(t, n)) / 2;
      return Buffer.concat([Buffer.from(`BT /${f} ${n} Tf ${x.toFixed(1)} ${y} Td <${win(t).toString('hex')}> Tj ET\n`)]);
    }));
    const corpo = seguro(8 + 2 * i, c);
    obj.push(Buffer.from(`<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]${girada ? '/Rotate 90' : ''}/Resources<</Font<</R 3 0 R/I 4 0 R/B 5 0 R>>>>/Contents ${8 + 2 * i} 0 R>>`));
    obj.push(Buffer.concat([Buffer.from(`<</Length ${corpo.length}>>stream\n`), corpo, Buffer.from('\nendstream')]));
  });
  const partes = [Buffer.from('%PDF-1.4\n')], onde = []; let n = partes[0].length;
  obj.forEach((o, i) => { onde.push(n); const b = Buffer.concat([Buffer.from(`${i + 1} 0 obj\n`), o, Buffer.from('\nendobj\n')]); partes.push(b); n += b.length; });
  partes.push(Buffer.from(`xref\n0 ${obj.length + 1}\n0000000000 65535 f \n${onde.map(o => String(o).padStart(10, '0') + ' 00000 n \n').join('')}trailer<</Size ${obj.length + 1}/Root 1 0 R/Info 6 0 R/ID[<${id.toString('hex')}><${id.toString('hex')}>]${cifra}>>\nstartxref\n${n}\n%%EOF\n`));
  return Buffer.concat(partes);
}

const rosto = (autor, titulo, sub, ed, editora, cidade, ano) => [[autor, 'R', 17, 740], ...titulo.map((t, i) => [t, 'B', 27, 600 - 34 * i]), [sub, 'I', 16, 590 - 34 * titulo.length], [ed, 'R', 13, 340], [editora, 'R', 14, 130], [cidade, 'R', 13, 108], [ano, 'R', 13, 88]].filter(l => l[0]);
const prosa = n => Array.from({ length: 30 }, (_, i) => [['O possuidor roedor que encontra o queijo sem dono visível exerce sobre ele', 'poder de fato, ainda que por poucos minutos, e disso decorrem efeitos que a', 'doutrina dos sótãos nem sempre percebeu com a necessária clareza.'][i % 3], 'R', 13, 760 - 22 * i, 'e']).concat([[String(n), 'R', 11, 60]]);
const livro = (autor, titulo, sub, ed, editora, cidade, ano) => [rosto(autor, titulo, sub, ed, editora, cidade, ano), prosa(7), prosa(8)];

export const EXEMPLOS = [
  ['scan_0041.pdf', livro('Ulpiano Roedor', ['Queijo e obrigação', 'natural'], 'ensaio sobre o adimplemento', '2ª edição', 'Sótão', 'Rio de Janeiro', '1995'), { titulo: 'QUEIJO E OBRIGAÇÃO NATURAL', autor: 'Ulpiano Roedor' }],
  ['cap 3 (1).pdf', [[['A posse do queijo', 'B', 24, 700], ['Clara Bigodes e Miguel Toca', 'R', 15, 660], ['In: Marta Celeiro (org.), Direito das coisas miúdas. São Paulo: Migalha, 2003', 'I', 12, 620], ...prosa(45).slice(8)], prosa(46)], { titulo: 'Microsoft Word - cap3.doc', autor: 'user' }],
  ['FARELO, Inês. Nexo causal e ratoeiras, 1997.pdf', [[['Revista de Direito dos Sótãos, v. 12, n. 3, Curitiba, jul./set. 1997, p. 88-109', 'R', 11, 780], ['Nexo causal e ratoeiras', 'B', 24, 700], ['Inês Farelo', 'R', 15, 660], ...prosa(88).slice(7)]]],
  ['tese_deposito_FINAL.pdf', [[['Universidade do Porão', 'R', 15, 770], ['Faculdade de Direito', 'R', 15, 748], ['Miguel Toca', 'I', 16, 640], ['O fato do gato', 'B', 28, 540], ['responsabilidade pela guarda de animais', 'I', 16, 505], ['Tese de doutorado em Direito', 'R', 14, 330], ['Niterói', 'R', 13, 108], ['2021', 'R', 13, 88]]], { titulo: 'O fato do gato', autor: 'Miguel Toca' }],
  ['L10406compilada.pdf', [[['Presidência da República', 'R', 15, 770], ['Lei n. 10.406, de 10 de janeiro de 2002', 'B', 20, 700], ['Institui o Código Civil.', 'I', 15, 660], ...prosa(1).slice(8)]]],
  ['acordao.pdf', [[['Superior Tribunal de Justiça', 'R', 15, 770], ['Recurso Especial n. 0.000.000/RJ', 'B', 21, 700], ['Relator: Min. Fulano de Tal', 'R', 14, 660], ['Ratoeira defeituosa. Dever de informar. Acórdão inventado.', 'I', 13, 620]]]],
  ['Contestação final FINAL v3.pdf', [[['Excelentíssimo Juízo da Vara Cível', 'R', 14, 760, 'e'], ['Processo 0000000-00.0000.0.00.0000', 'R', 14, 720, 'e'], ['Contestação', 'B', 24, 640], ...prosa(1).slice(9), ['15 de março de 2026', 'R', 13, 90]]]],
  ['TUDO MAIUSCULO.pdf', livro('ULPIANO DA SILVA ROEDOR', ['TRATADO DAS TOCAS', 'E DOS SÓTÃOS'], 'PARTE GERAL', '', 'EDITORA MIGALHA', 'SÃO PAULO', '1968')],
  ['pagina_deitada.pdf', livro('Inês Farelo', ['Mapa das tocas'], 'folha avulsa', '', 'Celeiro', 'Curitiba', '1971'), { girada: true }],
  ['so_imagem.pdf', [['0.97 0.95 0.88 rg 0 0 595 842 re f 0.25 g', ...Array.from({ length: 24 }, (_, i) => `80 ${730 - i * 26} ${i % 5 === 4 ? 260 : 430} 7 re f`)]]],
  ['com_senha.pdf', livro('Clara Bigodes', ['Segredos do celeiro'], 'memórias', '', 'Migalha', 'Niterói', '2010'), { senha: 'queijo' }],
  ...Array.from({ length: 9 }, (_, i) => [`digitalizado ${String(i + 1).padStart(2, '0')}.pdf`, livro('Marta Celeiro', ['Curso de direito', `dos roedores, v. ${i + 1}`], ['parte geral', 'obrigações', 'contratos', 'responsabilidade civil', 'coisas', 'família', 'sucessões', 'empresa', 'consumo'][i], '3ª edição', 'Migalha', 'São Paulo', String(2001 + i)), { titulo: `Curso de direito dos roedores, v. ${i + 1}`, autor: 'Marta Celeiro' }])
];
if (process.argv[1]?.endsWith('pdfs-ficticios.mjs')) {
  const pasta = process.argv[2]; if (!pasta) { console.error('Diga a pasta de saída'); process.exit(1); }
  mkdirSync(pasta, { recursive: true });
  for (const [nome, paginas, dados] of EXEMPLOS) writeFileSync(join(pasta, nome), pdf(paginas, dados), { flag: 'wx' });
  console.log(`${EXEMPLOS.length} PDFs em ${pasta}`);
}
