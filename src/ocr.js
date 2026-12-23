/* A aba OCR: o que cada PDF tem, os idiomas, a fila e o andamento. A leitura em si é feita no Rust, um arquivo por vez. */
import { $, aj, avisa, esc, fala, mudaUso, plural, resta, uso } from './comum.js';
import { chama, ouve } from './ponte.js';
import { arqs, entraCopia, listar, pedeSenha } from './lista.js';
import { MASCOTES } from './mascotes.js';

export const IDIOMAS = { por: 'Português', fra: 'Francês', eng: 'Inglês', spa: 'Espanhol', ita: 'Italiano', lat: 'Latim', deu: 'Alemão', frm: 'Francês antigo', grc: 'Grego antigo', ell: 'Grego moderno' };
let fila = null, aberta = false, irPara = () => {};
const voz = () => MASCOTES[aj.mascote], paginas = n => plural(n, 'página', 'páginas');
/* A cópia não aparece aqui como arquivo novo: ela é o resultado, na linha do original. */
const linhas = () => arqs.filter(a => !a.de || !arqs.includes(a.de));
const podeMarcar = a => !a.exame?.assinado && !['corrompido', 'sumiu', 'senha', 'protegido'].includes(a.ruim?.codigo);
const marcado = a => podeMarcar(a) && (a.quer ?? (!a.lido && a.exame?.sem_texto > 0));
/** Está só na nuvem e ninguém pediu para baixar. */
const longe = a => a.nuvem && !a.baixar;

/* ---------- O que cada PDF tem ---------- */
export async function examina(a) {
  if (a.exame || a.ruim || longe(a)) return;
  try { a.exame = await (a.olhando ??= chama('examinar', { id: a.id })); a.nuvem = false; } catch (e) { a.ruim = e; }
  a.olhando = null;
}
let andando = false;
async function examinaTodos() {
  if (andando) return; andando = true;
  for (let a; aberta && (a = linhas().find(x => !x.exame && !x.ruim && !longe(x)));) { await examina(a); pinta(a); }
  andando = false;
}

function situacao(a) {
  if (fila?.agora === a) return ['Lendo…', 'anda'];
  if (fila?.espera.includes(a)) return ['Na fila', 'anda'];
  if (a.lido) return a.lido;
  if (a.ruim) return [{ senha: 'Tem senha.', protegido: a.ruim.texto }[a.ruim.codigo] ?? a.ruim.texto, 'ruim'];
  if (longe(a)) return ['Está só na nuvem. O OCR vai baixá-lo antes.'];
  const e = a.exame; if (!e) return ['Olhando…'];
  if (e.assinado) return ['Tem assinatura digital. Não mexo nele, porque ela perderia o valor.', 'ruim'];
  const partes = e.sem_texto + e.com_texto;
  if (!partes) return [`${paginas(e.paginas)}, em branco`];
  if (!e.sem_texto) return [`${paginas(e.paginas)}. Já tem texto`, 'bom'];
  if (!e.com_texto) return [`${paginas(e.paginas)} sem texto`];
  return [e.olhadas < e.paginas ? `${paginas(e.paginas)}, parte delas sem texto` : `${paginas(e.paginas)}, ${e.sem_texto.toLocaleString('pt-BR')} sem texto`];
}

/* ---------- Lista ---------- */
function linha(a) {
  const li = document.createElement('li'); li.dataset.id = a.id;
  li.innerHTML = `<label><input type="checkbox" data-id="${a.id}"><span class="mola"><b>${esc(a.arquivo)}</b><small></small></span></label><span class="atos"></span>`;
  return li;
}
const daLinha = id => arqs.find(a => a.id === +id);
function pintaLinha(a, li) {
  const [t, tom = ''] = situacao(a), c = li.querySelector('input'), copia = a.copia && arqs.includes(a.copia);
  li.className = tom; c.checked = marcado(a); c.disabled = !!fila || !podeMarcar(a); li.querySelector('small').textContent = t;
  li.querySelector('.atos').innerHTML = copia ? '<button type="button" class="miudo" data-faz="nomear">Dar nome</button><button type="button" class="miudo" data-faz="mostrar">Ver na pasta</button>' : a.ruim?.codigo === 'senha' ? '<button type="button" class="miudo" data-faz="senha">Digitar a senha</button>' : '';
}
function pinta(a) { const li = $('ocrFilas').querySelector(`li[data-id="${a.id}"]`); if (li) pintaLinha(a, li); rodape(); }
function desenha() {
  for (const a of arqs) if (a.ruim?.codigo === 'senha' && a.det) a.ruim = null; // a senha foi dada na aba Renomear
  const l = linhas(); $('vazioOcr').hidden = !!l.length; $('leitura').hidden = !l.length;
  if (!aberta) return;
  $('ocrFilas').replaceChildren(...l.map(linha)); [...$('ocrFilas').children].forEach((li, i) => pintaLinha(l[i], li));
  rodape(); examinaTodos();
}
$('ocrFilas').addEventListener('change', e => { const a = daLinha(e.target.dataset.id); a.quer = e.target.checked; if (a.quer) a.lido = null; resumo = ''; pinta(a); });
$('ocrTodos').onchange = () => { const v = $('ocrTodos').checked; resumo = ''; for (const a of linhas()) if (podeMarcar(a)) { a.quer = v; if (v) a.lido = null; } desenha(); };
$('ocrFilas').addEventListener('click', async e => {
  const faz = e.target.closest('[data-faz]')?.dataset.faz; if (!faz) return;
  const a = daLinha(e.target.closest('li').dataset.id);
  if (faz === 'nomear') irPara('renomear', a.copia);
  if (faz === 'mostrar') chama('mostrar', { id: a.copia.id }).catch(x => avisa('Não consegui mostrar', x.texto));
  if (faz === 'senha' && await pedeSenha(a)) { pinta(a); examinaTodos(); }
});

/* ---------- Idiomas e opções ---------- */
$('idiomas').innerHTML = Object.entries(IDIOMAS).map(([k, n]) => `<label class="op"><input type="checkbox" value="${k}"><span>${n}</span></label>`).join('');
/* Quem lê. No automático, os leitores se ajudam; sozinho, cada um tem o seu forte. A lista vem do Rust, porque os da Apple só existem no Mac. */
let quem = [{ id: 'auto', nome: 'Auto', idiomas: Object.keys(IDIOMAS) }];
const SOBRE = {
  tesseract: 'O único que lê grego e francês antigo. Erra mais em foto de documento.',
  paddle: 'Vai bem em foto de documento e papel gasto. Bem mais lento em livro grande.',
  'vision-fast': 'É o que mais erra, até em página limpa. Serve para comparar.',
  'vision-accurate': 'Vai bem em foto de documento e papel gasto. Mais lento em livro grande.'
};
export function leitores(lista) {
  if (lista?.length) quem = lista;
  if (!quem.some(q => q.id === aj.leitor)) aj.leitor = 'auto'; // ajuste vindo de outro computador
  $('leitor').innerHTML = quem.map(q => `<option value="${q.id}">${esc(q.nome)}</option>`).join('');
}
const leitor = () => quem.find(q => q.id === aj.leitor);
/** Idiomas marcados que o leitor escolhido não conhece. */
const estranhos = () => aj.idiomas.filter(i => !leitor().idiomas.includes(i));
const naoLe = () => aj.idiomas.length > 0 && estranhos().length === aj.idiomas.length;
function notaLeitor() {
  const fora = estranhos(), outros = quem.length > 3 ? 'os outros ajudam' : 'o PaddleOCR ajuda', so = aj.idiomas.some(i => ['frm', 'grc', 'ell'].includes(i));
  $('notaLeitor').textContent = fora.length ? `Este leitor não conhece ${listar(fora.map(i => IDIOMAS[i].toLowerCase()))}. ${naoLe() ? 'Escolha outro.' : 'Esses trechos vão sair errados.'}`
    : aj.leitor !== 'auto' ? SOBRE[aj.leitor] : so ? 'Com grego ou francês antigo, só o Tesseract lê.' : `O Tesseract lê tudo, e ${outros} nas páginas difíceis.`;
  $('notaLeitor').classList.toggle('ruim', fora.length > 0);
}
const caixas = () => [...$('idiomas').querySelectorAll('input')];
export function mostraOpcoes() { for (const c of caixas()) c.checked = aj.idiomas.includes(c.value); $('pular').checked = aj.pular; $('endireitar').checked = aj.endireitar; $('leitor').value = aj.leitor; notaLeitor(); }
$('modoOcr').addEventListener('change', e => {
  // O modelo de francês antigo vai até cerca de 1600. Depois disso, ele só acerta junto com o de francês.
  if (e.target.value === 'frm' && e.target.checked) $('idiomas').querySelector('[value=fra]').checked = true;
  aj.idiomas = caixas().filter(c => c.checked).map(c => c.value); aj.pular = $('pular').checked; aj.endireitar = $('endireitar').checked; aj.leitor = $('leitor').value; notaLeitor();
  document.dispatchEvent(new Event('ajustes')); rodape();
});

/* ---------- Rodapé: o botão, o andamento e o resumo ---------- */
let resumo = '';
function rodape() {
  const todos = linhas(), l = todos.filter(marcado), podem = todos.filter(podeMarcar), falta = todos.some(a => !a.exame && !a.ruim && !longe(a));
  $('ocrTodos').checked = !!podem.length && podem.every(marcado); $('ocrTodos').indeterminate = l.length > 0 && l.length < podem.length; $('ocrTodos').disabled = !!fila || !podem.length;
  $('ocrQuantos').textContent = plural(todos.length, 'arquivo', 'arquivos');
  for (const c of $('modoOcr').querySelectorAll('input, select')) c.disabled = !!fila;
  $('ocrParar').hidden = $('ocrBarra').hidden = !fila; $('ocrIr').hidden = !!fila;
  if (fila) return andamento();
  const copias = todos.filter(a => a.copia && arqs.includes(a.copia) && !a.copia.hist.length);
  $('ocrIr').textContent = l.length ? `Fazer OCR em ${plural(l.length, 'arquivo', 'arquivos')}` : 'Fazer OCR'; $('ocrIr').disabled = !l.length || !aj.idiomas.length || naoLe() || !!uso.aba;
  $('ocrIr').classList.toggle('agir', !!l.length || !copias.length);
  $('ocrNomear').hidden = !copias.length || !!l.length; $('ocrNomear').textContent = copias.length > 1 ? 'Dar nome às cópias' : 'Dar nome à cópia';
  $('ocrTexto').textContent = uso.aba ? 'Espere a compactação terminar para fazer OCR.' : !aj.idiomas.length ? 'Marque ao menos um idioma.' : naoLe() ? 'O leitor escolhido não conhece esses idiomas. Troque para Auto.' : resumo ? resumo : l.length ? 'O original fica intacto. A cópia aparece na mesma pasta, com “(OCR)” no nome.' : falta ? 'Olhando o que cada arquivo tem…' : 'Marque os arquivos em que quer fazer OCR.';
}
$('ocrNomear').onclick = () => { const a = linhas().find(x => x.copia && arqs.includes(x.copia) && !x.copia.hist.length); if (a) irPara('renomear', a.copia); };

function andamento() {
  const f = fila, total = f.total || 1, p = Math.min(1, (f.antes + f.prontas) / total), tempo = resta(p, f.comeco);
  const num = n => n.toLocaleString('pt-BR'), onde = f.daqui ? `página ${num(Math.min(f.prontas + 1, f.daqui))} de ${num(f.daqui)}` : 'preparando';
  const frase = (f.quantos > 1 ? `arquivo ${f.vez} de ${f.quantos}, ` : '') + onde + tempo;
  if (f.parando || f.agora) $('ocrTexto').textContent = f.parando ? 'Parando…' : frase[0].toUpperCase() + frase.slice(1);
  $('ocrBarra').firstElementChild.style.width = p * 100 + '%'; $('ocrBarra').setAttribute('aria-valuenow', Math.round(p * 100));
  $('t-ocr').textContent = `OCR ${Math.round(p * 100)}%`;
}
ouve('ocr', ([prontas, total]) => {
  if (!fila || prontas < fila.prontas) return;
  if (fila.parando) chama('parar'); // o pedido chegou antes de este arquivo começar
  fila.prontas = prontas; fila.daqui = total; andamento();
});

/** O que aconteceu com um arquivo, em português. */
function conta(r) {
  if (!r.arquivo && !r.lidas) return [r.puladas ? 'Todas as páginas já tinham texto. Não criei cópia.' : r.com_falha ? 'Não consegui abrir as páginas. Não criei cópia.' : 'Não achei letras nas páginas. Não criei cópia.', 'ruim'];
  const notas = [];
  if (r.puladas) notas.push(`${paginas(r.puladas)} já ${r.puladas === 1 ? 'tinha' : 'tinham'} texto`);
  if (r.sem_nada) notas.push(`${paginas(r.sem_nada)} sem letras`);
  if (r.endireitadas) notas.push(`${paginas(r.endireitadas)} ${r.endireitadas === 1 ? 'endireitada' : 'endireitadas'}`);
  let t = `Pronto: ${paginas(r.lidas)} ${r.lidas === 1 ? 'virou' : 'viraram'} texto.`;
  if (notas.length) t += ` ${listar(notas)}.`;
  if (r.com_falha) t += ` Atenção: ${paginas(r.com_falha)} não ${r.com_falha === 1 ? 'abriu e ficou' : 'abriram e ficaram'} como no original.`;
  if (r.era_pdfa) t += ' O original é PDF/A, e a cópia pode não ser mais.';
  if (r.nome_encurtado) t += ' O nome da cópia foi encurtado para caber.';
  return [t, 'bom'];
}

$('ocrIr').onclick = async () => {
  const l = linhas().filter(marcado); if (!l.length || fila || uso.aba) return;
  const peso = a => a.exame?.paginas || 1;
  fila = { espera: [...l], agora: null, vez: 0, quantos: l.length, antes: 0, prontas: 0, daqui: 0, total: l.reduce((s, a) => s + peso(a), 0), comeco: Date.now() };
  const opcoes = { idiomas: [...aj.idiomas], pular: aj.pular, endireitar: aj.endireitar, leitor: aj.leitor }; let feitas = 0, falhas = 0;
  resumo = ''; mudaUso('ocr'); desenha(); fala(voz().lendo || '', true);
  while (fila.espera.length && !fila.parando) {
    const a = fila.agora = fila.espera.shift(); fila.vez++; fila.prontas = fila.daqui = 0;
    if (!arqs.includes(a)) continue; // saiu da lista enquanto esperava
    pinta(a); $('ocrFilas').querySelector(`li[data-id="${a.id}"]`)?.scrollIntoView({ block: 'nearest' });
    try {
      const r = await chama('fazer_ocr', { id: a.id, opcoes }); a.nuvem = false;
      a.lido = conta(r); a.quer = false; fila.agora = null;
      if (r.arquivo) { feitas++; a.copia = entraCopia(r.arquivo, a); } else falhas++;
    } catch (e) {
      a.lido = [e.codigo === 'cancelado' ? 'Cancelado. Não criei cópia.' : e.texto, e.codigo === 'cancelado' ? '' : 'ruim'];
      if (e.codigo === 'senha') { a.ruim = e; a.lido = null; }
      a.quer = false; if (e.codigo !== 'cancelado') falhas++;
      if (e.codigo === 'disco') fila.parando = true;
    }
    fila.antes += peso(a); fila.prontas = 0; fila.agora = null; pinta(a);
  }
  const parou = fila.parando; fila = null; $('t-ocr').textContent = 'OCR'; mudaUso(null);
  resumo = [parou ? 'Parei.' : 'Terminei.', feitas ? `${plural(feitas, 'cópia criada', 'cópias criadas')}, na mesma pasta do original.` : 'Nenhuma cópia criada.', falhas ? 'Veja na lista o que ficou de fora.' : ''].filter(Boolean).join(' ');
  desenha(); if (aberta || feitas) fala(parou ? 'Parei. Os originais estão como estavam.' : feitas ? voz().lido || '' : 'Nada mudou nos seus arquivos.', true);
};
$('ocrParar').onclick = () => { if (!fila) return; fila.parando = true; $('ocrParar').disabled = true; andamento(); chama('parar').finally(() => { $('ocrParar').disabled = false; }); };

/* ---------- Ligação com o resto ---------- */
export function prepara(ir) { irPara = ir; }
export function mostra(on) { aberta = on; if (on) desenha(); }
/** Vem do botão da aba Renomear: deixa só esse arquivo marcado. */
export function so(a) { resumo = ''; if (!fila) for (const x of linhas()) x.quer = x === a; if (!fila) a.lido = null; }
export const dicas = () => {
  if (fila) return ['Pode usar as outras abas enquanto eu leio.', 'Livro grande demora alguns minutos. O computador não vai dormir no meio.'];
  if (!linhas().length) return ['Página fotografada vira texto que dá para procurar e copiar. Arraste um PDF para cá.'];
  return ['Marquei os que têm página sem texto. Confira os idiomas e clique no botão amarelo.', 'Livro antigo em francês? Marque também “Francês antigo”.', 'O PDF assinado digitalmente eu não toco. Mexer nele invalidaria a assinatura.', 'Quanto menos idiomas marcados, mais rápido e mais certo eu leio.'];
};
document.addEventListener('lista', desenha); document.addEventListener('uso', () => { if (aberta) rodape(); });
