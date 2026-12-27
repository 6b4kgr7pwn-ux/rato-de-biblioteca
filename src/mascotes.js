/* Os desenhos dos personagens não estão sob a licença MIT do código: veja PERSONAGENS-E-MARCA.md. */
/* Os assistentes, desenhados aqui em pixels: cada letra é uma cor da tabela COR. Também servem ao ícone do app. */
export const COR = { K: '#1b1c28', G: '#8f95a3', L: '#c9cdd6', P: '#f0a3b1', W: '#fff', E: '#1b1c28', S: '#5a2c12', B: '#b5302b', D: '#86201d', C: '#fff6d8',
  Y: '#ffc83d', O: '#d98f0a', N: '#13138a', M: '#2a2fc0', T: '#0a7c7a', A: '#b4c0da', H: '#8593b8', V: '#2f6b46', R: '#c8452f', F: '#f4efe6', Z: '#1f2a44', Q: '#e0a526', w: '#fff' };
export const RATO = [
  '...KKKKK........KKKKK...', '..KGGGGGK......KGGGGGK..', '.KGGPPPGGK....KGGPPPGGK.', '.KGPPPPPGK....KGPPPPPGK.',
  '.KGPPPPPGKKKKKKGPPPPPGK.', '.KGGPPPGGGGGGGGGGPPPGGK.', '..KGGGGGGGGGGGGGGGGGGK..', '...KKGGGGGGGGGGGGGGKK...',
  '....KSSSSSGGGGSSSSSK....', '....KSWWWSSSSSSWWWSK....', '....KSWEWSGGGGSWEWSK....', '....KSWEWSGGGGSWEWSK....',
  '....KSSSSSGGGGSSSSSK....', '.K..KGGLLLLPPLLLLGGK..K.', '..KKKGLLLLLPPLLLLLGKKK..', '.K..KGLLLLLKKLLLLLGK..K.',
  '.....KGLLLKLLKLLLGK.....', '..KKKKKKGGLLLLGGKKKKKK..', '.KBBBBBBKKGGGGKKBBBBBBK.', '.KBCCCCCCBKGGKBCCCCCCBK.',
  '.KBCCCCCCCBKKBCCCCCCCBK.', '.KPPCCCCCCBDDBCCCCCCPPK.', '.KBCCCCCCCBDDBCCCCCCCBK.', '.KKKKKKKKKKKKKKKKKKKKKK.'
];
const TRACA = [
  '.KK..................KK.', 'K..KK..............KK..K', '.....KK..........KK.....', '.......K........K.......',
  '........KKKKKKKK........', '.......KLAAAAAAAK.......', '......KLAAAAAAAAAK......', '......KAAAAAAAAAAK......',
  '......KWWWAAAAWWWK......', '......KWEWAAAAWEWK......', '......KWEWAAAAWEWK......', '......KAAAAAAAAAAK......',
  '......KPPAKAAKAPPK......', '.......KAAAKKAAAK.......', '......KHHHHHHHHHHK......', '...KKKKLAAAAAAAAAKKKK...',
  '..KAAK.KHHHHHHHHK.KAAK..', '.KKKKKKKKLAAAAAKKKKKKKK.', '.KVCCCCCCKHHHHKCCCCCCVK.', '.KVCHHHHCCKKKKCCHHHHCVK.',
  '.KVCCCCCCCKVVKCCCCCCCVK.', '.KVCHHHHHCKVVKCHHHK..KK.', '.KVCCCCCCCKVVKCCCCCK....', '.KKKKKKKKKKKKKKKKKKK....'
];
const GALLUS = [
  '.........KK..KKK........', '....KKK.KRRKKRRRK.......', '...KRRRKKRRKRRRRK.......', '...KRRRRRRRRRRRRK.......',
  '....KRRRRRRRRRRRK.......', '....KFKKRRRRKKKFFK......', '...KFFFFKKKKFFFFFFK.....', '...KFFKKFFFFFFKKFFK.....',
  '..KFFFFFFFFFFFFFFFFK....', '..KFFFFFFFFFFFFFFFFK....', '..KFFFEwFFFFFFFEwFFK....', '..KFFFEEFFKKKFFEEFFK....',
  '..KFFFEEFKQQQKFEEFFK....', '..KFFFFFKQQQQQKFFFFK....', '...KFFFFKQQQQQKFFFK.....', '...KFFFFFKKKKKFFFFK.KKK.',
  '....KFFFFKRKRKFFFK.KFFFK', '.....KKKFKRRRKFKKK.KFFFK', '...KKZZZKKWKWKKZZZKKFFK.', '..KZZZZZKWWKWWKZZZZZKK..',
  '.KZZZZZZKWWKWWKZZZZZZK..', '.KZZKZZZKWWKWWKZZZZZK...', '.KZZKZZZZKKZKKZZZZKK....', '.KKKKKKKKKKKKKKKKKK.....'
];
const DISCO = [
  '.KKKKKKKKKKKKKKKKKKKKK..', '.KMMMKLLLLLLLLLLLKMMMMK.', '.KMNNKLLLLLLKKKLLKNNNNK.', '.KMNNKLLLLLLKKKLLKNNNNK.',
  '.KMNNKLLLLLLKKKLLKNNNNK.', '.KMNNKLLLLLLKKKLLKNNNNK.', '.KMNNKKKKKKKKKKKKKNNNNK.', '.KMNNNNNNNNNNNNNNNNNNNK.',
  '.KMNKKKKKKKKKKKKKKKKNNK.', '.KMNKYYYYYYYYYYYYYYKNNK.', '.KMNKWWWWWWWWWWWWWWKNNK.', '.KMNKWWEEWWWWWWEEWWKNNK.',
  'KKMNKWWEEWWWWWWEEWWKNNKK', 'KMMNKWWEEWWWWWWEEWWKNNKM', 'KKMNKWWWWWWWWWWWWWWKNNKK', '.KMNKWPPWEWWWWEWPPWKNNK.',
  '.KMNKWWWWWEEEEWWWWWKNNK.', '.KMNKWWWWWWWWWWWWWWKNNK.', '.KMNKWWWWWWWWWWWWWWKNNK.', '.KNNKKKKKKKKKKKKKKKKNNK.',
  '.KKKKKKKKKKKKKKKKKKKKKK.', '......KK........KK......', '......KK........KK......', '.....KKKK......KKKK.....'
];

/* O queijo da aba Compactar, que encolhe conforme a compactação, e a mordida na ponta dele. */
export const QUEIJO = `<svg aria-hidden="true" viewBox="0 0 60 18" preserveAspectRatio="xMinYMid slice"><path fill="#1b1c28" d="M0 4h2V2h4V0h54v3h-2v3h-2v4h2v3h2v5H0z"/><path fill="#ffe08a" d="M1 5h2V3h4V1h52v1h-2v3H1z"/><path fill="#ffc83d" d="M1 6h54v5h2v3h2v3H1z"/><path fill="#d98f0a" d="M6 8h5v4H6zM18 11h7v4h-7zM31 7h4v3h-4zM42 10h7v5h-7zM1 16h58v1H1z"/><path fill="#a86a00" d="M6 8h5v1H6zM18 11h7v1h-7zM31 7h4v1h-4zM42 10h7v1h-7z"/></svg>`;
export const MORDIDA = '<svg aria-hidden="true" class="mordida" viewBox="0 0 3 18" preserveAspectRatio="none"><path fill="#1b1c28" d="M1 0h2v18H0v-3h1v-3H0V9h1V7H0V4h1z"/><path fill="#b9bdc4" d="M2 0h1v18H1v-3h1v-3H1V9h1V7H1V4h1z"/></svg>';

/* `fundo` é o branco dos olhos, por baixo, para a piscada. Cada um fala do seu jeito, mas diz a mesma coisa. */
export const MASCOTES = {
  rato: { nome: 'Ratinho', desenho: RATO, fundo: 'M6 9h3v3H6zM15 9h3v3h-3z', chegou: 'Voltei! Guardaram queijo?', ola: 'Olá! Arraste um PDF para cá e eu ajudo a dar nome a ele.',
    feito: 'Feito. Se errou, é só desfazer.', fim: 'Estante arrumada! Nenhum “FINAL v3” à vista.', desfeito: 'Nome antigo de volta. Ninguém viu nada.',
    lendo: 'Lendo… óculos postos, silêncio na sala.', lido: 'Li tudo. Agora dá para procurar palavras dentro do PDF.', mordendo: 'Nhac, nhac… roendo só o que sobra.', mordido: 'Nhac! Os originais continuam ao lado, inteiros.' },
  traca: { nome: 'Traça', desenho: TRACA, fundo: 'M7 8h3v3H7zM14 8h3v3h-3z', chegou: 'Cheguei pela lombada. Por onde começamos?', ola: 'Olá! Arraste um PDF para cá. Prometo ler sem morder.',
    feito: 'Feito, e sem furar nenhuma página.', fim: 'Tudo em ordem. Que estante apetitosa!', desfeito: 'Nome antigo de volta, sem uma mordida.',
    lendo: 'Lendo… e só lendo, prometo.', lido: 'Devorei cada página, no bom sentido. Já dá para procurar palavras.', mordendo: 'Mordiscando as imagens. As letras, eu respeito.', mordido: 'Mais leve, e os originais seguem inteiros ao lado.' },
  gallus: { nome: 'Maître Gallus', nota: 'da Legálica', desenho: GALLUS, fundo: 'M6 10h2v3H6zM15 10h2v3h-2z', corFundo: '#f4efe6', chegou: 'Maître Gallus, às ordens. Cocoricó, data venia.', ola: 'Bonjour! Traga os autos: arraste um PDF para cá.',
    feito: 'Deferido. Se houver recurso, é só desfazer.', fim: 'Nada mais havendo a tratar, encerro a sessão.', desfeito: 'Decisão reformada: o nome antigo voltou.',
    lendo: 'Autos conclusos para leitura. Silêncio no plenário.', lido: 'Autos lidos e transcritos. Pode procurar qualquer palavra.', mordendo: 'Reduzindo os autos ao essencial. Um instante.', mordido: 'Autos mais leves. Os originais permanecem ao lado, íntegros.' },
  disco: { nome: 'Disquete', desenho: DISCO, fundo: 'M7 11h2v3H7zM15 11h2v3h-2z', chegou: '1,44 MB de pura disposição. Em que ajudo?', ola: 'Olá! Arraste um PDF para cá. Eu cuido do resto da ficha com você.',
    feito: 'Gravado. Dá para desfazer.', fim: 'Lote completo, sem setor defeituoso.', desfeito: 'Nome antigo restaurado.',
    lendo: 'Lendo… um setor de cada vez.', lido: 'Leitura completa. Já dá para procurar palavras no PDF.', mordendo: 'Compactando… no meu tempo, tudo cabia em 1,44 MB.', mordido: 'Espaço liberado. Os originais continuam ao lado.' },
  nada: { nome: 'Nenhum' }
};

/** O desenho em SVG. As cores vão em atributos, porque a regra de segurança do app não aceita estilo embutido. */
export function pinta({ desenho, fundo, corFundo = '#fff' }) {
  let corpo = '', olhos = '';
  desenho.forEach((linha, y) => {
    for (let x = 0; x < linha.length;) {
      const c = linha[x]; let n = 1;
      while (linha[x + n] === c) n++;
      if (COR[c]) {
        const q = `<rect x="${x}" y="${y}" width="${n}" height="1" fill="${COR[c]}"/>`;
        if ((c === 'E' || c === 'w') && y > 7 && y < 14) olhos += q; else corpo += q;
      }
      x += n;
    }
  });
  return `<svg viewBox="0 0 24 24" aria-hidden="true"><path fill="${corFundo}" d="${fundo}"/>${corpo}<g class="olho">${olhos}</g></svg>`;
}
