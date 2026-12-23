// Grava tests/nomes-iguais.json: fichas variadas e o nome que cada uma tem de receber, no Mac e no Windows.
// As conferências dos dois sistemas refazem todos os nomes dentro da janela do app e comparam letra por letra.
// Uso, só quando uma regra de nome mudar de propósito: node scripts/nomes-iguais.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const ABNT = createRequire(import.meta.url)('../src/abnt.js'), destino = new URL('../tests/nomes-iguais.json', import.meta.url);

const longo = 'Da responsabilidade civil pelo desaparecimento de queijos em depósitos coletivos e das suas repercussões sobre a boa-fé objetiva, a posse e a prescrição aquisitiva entre roedores vizinhos';
const FICHAS = [
  ['livro', { autores: 'Ulpiano Roedor', titulo: 'Queijo e obrigação natural', subtitulo: 'ensaio sobre o adimplemento', edicao: '2', cidade: 'Rio de Janeiro', editora: 'Sótão', ano: '1995' }],
  ['livro', { autores: 'Ulpiano Roedor'.normalize('NFD'), titulo: 'Ação, sucessão e coração'.normalize('NFD'), cidade: 'São Paulo'.normalize('NFD'), ano: '1968' }],
  ['livro', { autores: 'João da Silva Júnior; Maria dos Anjos; José d’Ávila; Ana Paula Bodin de Moraes', titulo: 'Tratado: das "tocas" e/ou dos sótãos?', ano: '[1968?]' }],
  ['livro', { autores: 'Ἀριστοτέλης', titulo: 'Ἠθικὰ Νικομάχεια', subtitulo: 'ὁ λόγος τῆς δικαιοσύνης', cidade: 'Ἀθῆναι', ano: '1894' }],
  ['livro', { autores: 'Günther Groß; Şükrü Işık; Łukasz Żółw', titulo: 'Straße, Maß und ﬁnanzielle Œuvres', cidade: 'Köln', editora: 'Mäuse & Söhne', ano: '2001' }],
  ['livro', { autores: 'François de l’Estang', titulo: 'Traité des obligations où il eſt parlé du fromage', edicao: 'nouvelle', cidade: 'Paris', ano: 'MDCCLXI' }],
  ['livro', { autores: 'Marta Celeiro', titulo: longo, subtitulo: longo.toLowerCase(), edicao: '10', cidade: 'Belo Horizonte', editora: 'Migalha', ano: '2020' }],
  ['livro', { autores: 'Ἀριστοτέλης', titulo: 'περὶ τῆς τῶν μυῶν δικαιοσύνης καὶ τοῦ τυροῦ '.repeat(5), ano: '1894' }],
  ['livro', { titulo: 'con' }], ['livro', { titulo: 'LPT1' }], ['livro', { titulo: '~$rascunho_vti_ ...' }], ['livro', { titulo: '  .Queijo 🐭   ratoeira…  ' }], ['livro', {}],
  ['capitulo', { autores: 'Clara Bigodes; Miguel Toca', titulo: 'A posse do queijo', orgs: 'Marta Celeiro', livro: 'Direito das coisas miúdas', edicao: '3', cidade: 'São Paulo', editora: 'Migalha', ano: '2003', paginas: '45-71' }],
  ['capitulo', { autores: 'Clara Bigodes', titulo: longo, orgs: 'Marta Celeiro; Inês Farelo; Miguel Toca; Ulpiano Roedor', livro: longo, livroSubtitulo: 'parte geral', ano: '2003', paginas: '45–71' }],
  ['artigo', { autores: 'Inês Farelo', titulo: 'Nexo causal e ratoeiras', revista: 'Revista de Direito dos Sótãos', cidade: 'Curitiba', volume: '12', numero: '3', paginas: '88-109', periodo: 'jul./set.', ano: '1997' }],
  ['tese', { autores: 'Miguel Toca', titulo: 'O fato do gato', trabalho: 'Tese', programa: 'Direito', faculdade: 'Faculdade de Direito', instituicao: 'Universidade do Porão', cidade: 'Niterói', ano: '2021' }],
  ['legislacao', { jurisdicao: 'Brasil', norma: 'Lei nº 10.406', data: '10/1/2002', apelido: 'Código Civil', publicacao: 'Diário Oficial da União' }],
  ['legislacao', { jurisdicao: 'São Paulo (Estado)', norma: 'Decreto nº 42.822', data: '20 de janeiro de 1998', apelido: longo }],
  ['jurisprudencia', { jurisdicao: 'Brasil', tribunal: 'Superior Tribunal de Justiça', orgao: '3ª Turma', caso: 'REsp 0.000.000/RJ', tema: 'Ratoeira defeituosa', relator: 'Min. Fulano de Tal', data: '15/3/2026' }],
  ['peca', { especie: 'Contestação', partes: 'Roedor x Celeiro', processo: '0000000-00.0000.0.00.0000', data: '15/3/2026' }],
  ['outro', { descricao: 'Carteira de identidade', pessoa: 'Clara Bigodes', detalhe: 'frente e verso', data: '2/2/2020' }]
];
const PASTAS = ['', '/Users/ana/OneDrive - Escritório/Biblioteca', 'C:\\Users\\João\\OneDrive\\Livros', 'C:\\Users\\João\\Documentos\\' + 'Processos antigos do escritório\\'.repeat(4)];
const casos = [];
for (const [tipo, ficha] of FICHAS) for (const modelo of ['enxuto', 'medio', 'completo']) for (const pasta of PASTAS) casos.push([tipo, modelo, ficha, pasta]);
const nome = ([tipo, modelo, ficha, pasta]) => { const n = ABNT.nomear(tipo, modelo, ficha, {}, pasta).nome; return [n, ABNT.semConflito(n, [n.toLocaleUpperCase('pt-BR').normalize('NFD')])]; };
let vinte = []; try { vinte = JSON.parse(readFileSync(destino, 'utf8')).vinte; } catch { /* primeira vez */ }
const linha = l => l.map(x => '  ' + JSON.stringify(x)).join(',\n');
writeFileSync(destino, `{\n"casos": [\n${linha(casos.map(c => [...c, ...nome(c)]))}\n],\n"vinte": [\n${linha(vinte)}\n]\n}\n`);
console.log(`${casos.length} nomes gravados, ${new Set(casos.map(c => nome(c)[0])).size} diferentes`);
