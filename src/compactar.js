/* A aba Compactar: o que esperar de cada arquivo, as opções, os perfis, a fila e o "Exportar em .md".
   Quem encolhe as imagens e quem grava o texto é o Rust, um arquivo por vez. */
import { $, aj, avisa, esc, fala, mb, mudaUso, pergunta, plural, resta, uso } from './comum.js';
import { chama, ouve } from './ponte.js';
import { arqs, entraCopia, listar, pedeSenha } from './lista.js';
import { MASCOTES, MORDIDA, pinta as desenho, QUEIJO } from './mascotes.js';

const NIVEIS = { leve: ['Leve', 'quase sem perda'], recomendada: ['Recomendada', 'boa para ler na tela'], extrema: ['Extrema', 'imagem mais pobre'] };
const CORES = { original: 'cor original', cinza: 'tons de cinza', pb: 'preto e branco' }, DPIS = [150, 200, 300, 400], SEM_JEITO = ['corrompido', 'sumiu', 'senha', 'protegido'];
/** `balanco` é o tamanho somado, antes e depois, do que acabou de ser compactado. */
let fila = null, aberta = false, irPara = () => {}, resumo = '', balanco = null;
const voz = () => MASCOTES[aj.mascote], paginas = n => plural(n, 'página', 'páginas'), op = () => aj.compactar;
/* A cópia compactada não aparece aqui como arquivo novo: ela é o resultado, na linha do original. A cópia com OCR aparece. */
const linhas = () => arqs.filter(a => !a.compacto || !arqs.includes(a.de));
const temCopia = a => a.leve && arqs.includes(a.leve);
const podeMarcar = a => !SEM_JEITO.includes(a.ruim?.codigo);
/* Quando há a cópia com OCR, é ela que interessa. */
const marcado = a => podeMarcar(a) && (a.vai ?? (!a.feito && !a.assinado && !(a.copia && arqs.includes(a.copia))));
const encolhe = a => marcado(a) && !a.assinado;
const longe = a => a.nuvem && !a.baixar;

/* ---------- Opções ---------- */
/** O que o Rust entende. As resoluções e qualidades de cada nível estão lá. */
const opcoes = (o = op()) => ({ nivel: o.nivel, teto: o.teto, modo: o.achatar ? 'achatar' : o.uniforme ? 'igualar' : 'reduzir', dpi: o.dpi, cor: o.cor });
const chave = () => JSON.stringify(opcoes());
const espera = a => a.previsoes?.[chave()];
/** Aproveita só o que faz sentido, porque o arquivo de ajustes pode ter sido editado à mão. */
export function saneia(g) {
  const o = { nivel: 'recomendada', teto: 5, uniforme: false, achatar: false, dpi: 200, cor: 'original' }; if (!g || typeof g !== 'object') return o;
  if (g.nivel in NIVEIS || g.nivel === 'teto') o.nivel = g.nivel;
  if (Number.isFinite(g.teto)) o.teto = limita(g.teto);
  for (const k of ['uniforme', 'achatar']) o[k] = g[k] === true;
  if (DPIS.includes(g.dpi)) o.dpi = g.dpi;
  if (g.cor in CORES) o.cor = g.cor;
  return o;
}
const limita = v => Math.min(200, Math.max(.5, Math.round(v * 10) / 10)), num = n => n.toLocaleString('pt-BR');
$('niveis').innerHTML = Object.entries(NIVEIS).map(([k, [n, o]]) => `<label class="op"><input type="radio" name="nivel" value="${k}"><span>${n} <small>${o}</small></span></label>`).join('');
$('dpi').innerHTML = DPIS.map(d => `<option>${d}</option>`).join('');
export function mostraOpcoes() {
  const o = op(), igual = o.uniforme || o.achatar;
  for (const r of $('modoComp').querySelectorAll('[name=nivel]')) r.checked = r.value === o.nivel;
  if (document.activeElement !== $('teto')) $('teto').value = o.teto;
  $('uniforme').checked = igual; $('achatar').checked = o.achatar; $('dpi').value = o.dpi; $('cor').value = o.cor;
  for (const c of $('modoComp').querySelectorAll('input,select,button')) c.disabled = !!fila;
  $('uniforme').disabled = !!fila || o.achatar; $('dpi').disabled = !!fila || !igual;
  const notas = [];
  if (o.cor === 'pb') notas.push('Preto e branco prejudica fotografia e carimbo claro.');
  if (o.achatar) notas.push('Cada página vira imagem, como numa impressora. O texto continua dando para procurar.');
  else if (o.cor !== 'original') notas.push('Só as imagens mudam de cor. Letras e traços nativos ficam como estão.');
  if (igual && l_menor() < o.dpi * .97) notas.push(`Há páginas com menos de ${o.dpi} DPI: aumentar não recupera nitidez.`);
  $('notaComp').textContent = notas.join(' '); $('notaComp').hidden = !notas.length;
  perfis();
}
const l_menor = () => Math.min(...linhas().filter(encolhe).map(a => espera(a)?.resolucoes?.[0] ?? Infinity));
function mudaOpcoes(novas) { aj.compactar = saneia({ ...op(), ...novas }); limpa(); document.dispatchEvent(new Event('ajustes')); mostraOpcoes(); for (const a of linhas()) { if (marcado(a)) a.feito = null; if (!a.feito) pinta(a); } rodape(); preve(); }
const limpa = () => { resumo = ''; balanco = null; };
let digitando;
$('teto').addEventListener('input', () => { clearTimeout(digitando); digitando = setTimeout(() => { if (+$('teto').value > 0) mudaOpcoes({ teto: +$('teto').value, nivel: 'teto' }); }, 450); });
$('teto').addEventListener('blur', () => { $('teto').value = op().teto; });
$('teto').addEventListener('focus', () => { if (op().nivel !== 'teto') mudaOpcoes({ nivel: 'teto' }); });
$('modoComp').addEventListener('change', e => {
  const c = e.target;
  if (c.name === 'nivel') mudaOpcoes({ nivel: c.value });
  if (c.id === 'uniforme') mudaOpcoes({ uniforme: c.checked });
  if (c.id === 'achatar') mudaOpcoes({ achatar: c.checked });
  if (c.id === 'dpi') mudaOpcoes({ dpi: +c.value });
  if (c.id === 'cor') mudaOpcoes({ cor: c.value });
  if (c.id === 'perfil' && aj.perfis[c.value]) mudaOpcoes(aj.perfis[c.value]);
});

/* ---------- Perfis de protocolo ---------- */
const mesmo = p => JSON.stringify(opcoes(p)) === chave();
function perfis() {
  const i = aj.perfis.findIndex(mesmo);
  $('perfil').innerHTML = `<option value="">${aj.perfis.length ? 'Escolher perfil' : 'Nenhum perfil salvo'}</option>` + aj.perfis.map((p, n) => `<option value="${n}">${esc(p.nome)}</option>`).join('');
  $('perfil').value = i < 0 ? '' : i; $('perfil').disabled = !!fila || !aj.perfis.length;
  $('salvarPerfil').hidden = i >= 0; $('apagarPerfil').hidden = i < 0;
}
const descreve = o => [o.nivel === 'teto' ? `até ${num(o.teto)} MB` : NIVEIS[o.nivel][0].toLowerCase(), o.achatar ? `achatado em ${o.dpi} DPI` : o.uniforme ? `${o.dpi} DPI` : '', o.cor === 'original' ? '' : CORES[o.cor]].filter(Boolean).join(', ');
$('salvarPerfil').onclick = async () => {
  const nome = (await pergunta('Salvar perfil', `<p>Guarda as opções de agora: <b>${esc(descreve(op()))}</b>.</p><label class="menor" for="nomePerfil">Nome do perfil</label><input type="text" id="nomePerfil" maxlength="60" placeholder="Por exemplo, o tribunal e o sistema">`, [['Cancelar', ''], ['Salvar', 'sim', true]], () => $('nomePerfil').value))?.trim();
  if (nome === undefined) return; if (!nome) return fala('Não salvei: faltou o nome do perfil.', true);
  const i = aj.perfis.findIndex(p => p.nome.toLowerCase() === nome.toLowerCase());
  if (i >= 0 && await pergunta('Já existe um perfil com esse nome', `<p>“${esc(aj.perfis[i].nome)}” guarda: ${esc(descreve(aj.perfis[i]))}.</p>`, [['Manter o antigo', ''], ['Trocar pelo novo', 'sim', true]]) !== 'sim') return;
  aj.perfis.splice(i < 0 ? aj.perfis.length : i, i < 0 ? 0 : 1, { nome, ...op() }); document.dispatchEvent(new Event('ajustes')); perfis(); fala(`Guardei o perfil “${nome}”.`, true);
};
$('apagarPerfil').onclick = async () => {
  const p = aj.perfis[$('perfil').value]; if (!p) return;
  if (await pergunta('Apagar o perfil?', `<p>“${esc(p.nome)}”: ${esc(descreve(p))}.</p>`, [['Manter', ''], ['Apagar', 'sim', true]]) !== 'sim') return;
  aj.perfis.splice(aj.perfis.indexOf(p), 1); document.dispatchEvent(new Event('ajustes')); perfis();
};

/* ---------- O que esperar ---------- */
let andando = false;
async function preve() {
  if (andando) return; andando = true;
  const falta = a => podeMarcar(a) && !a.assinado && !longe(a) && !espera(a) && (marcado(a) || !a.feito);
  for (let a; aberta && !fila && (a = linhas().find(x => falta(x) && marcado(x)) ?? linhas().find(falta));) {
    const k = chave(); a.previsoes ??= {};
    try { const p = await chama('prever_compactacao', { id: a.id, opcoes: opcoes() }); a.previsoes[k] = p; a.assinado = p.assinado; a.bytes = p.antes; }
    catch (e) { if (SEM_JEITO.includes(e.codigo)) a.ruim = e; else a.previsoes[k] = { falhou: true }; }
    pinta(a); mostraOpcoes(); rodape();
  }
  andando = false;
}
const ganha = p => p.depois < p.antes * .99;

function situacao(a) {
  if (fila?.agora === a) return [fila.md ? 'Lendo o texto…' : 'Compactando…', 'anda'];
  if (fila?.espera.includes(a)) return ['Na fila', 'anda'];
  if (a.feito) return a.feito;
  if (a.ruim) return [a.ruim.codigo === 'senha' ? 'Tem senha.' : a.ruim.texto, 'ruim'];
  if (a.assinado) return ['Tem assinatura digital. Não compacto, porque ela perderia o valor.', 'ruim'];
  const agora = mb(a.bytes); if (longe(a)) return [`${agora}. Está só na nuvem, e será baixado antes.`];
  const p = espera(a); if (!p) return [`${agora}. Calculando…`]; if (p.falhou) return [agora];
  const r = p.resolucoes, d = r ? (r[1] - r[0] < 8 ? `, ${num(r[1])} DPI` : `, de ${num(r[0])} a ${num(r[1])} DPI`) : p.paginas ? ', sem página escaneada' : '';
  const base = `${paginas(p.paginas)}${d}. ${agora}`;
  if (p.coube === false) return [`${base}. Não deve caber em ${num(op().teto)} MB: chega a uns ${mb(p.depois)}`, 'ruim'];
  if (p.coube && p.depois === p.antes) return [`${base}. Já cabe`, 'bom'];
  if (p.depois > p.antes * 1.01) return [`${base}, e vai para uns ${mb(p.depois)}. Com essas opções, ele cresce`, 'ruim'];
  return [ganha(p) ? `${base}, e vai para uns ${mb(p.depois)}` : `${base}. Não fica menor com essas opções`];
}

/* ---------- Lista ---------- */
function linha(a) {
  const li = document.createElement('li'); li.dataset.id = a.id;
  li.innerHTML = `<label><input type="checkbox" data-id="${a.id}"><span class="mola"><b>${esc(a.arquivo)}</b><small></small></span></label><span class="atos"></span>`;
  return li;
}
const daLinha = id => arqs.find(a => a.id === +id), ato = (faz, t) => `<button type="button" class="miudo" data-faz="${faz}">${t}</button>`;
function pintaLinha(a, li) {
  const [t, tom = ''] = situacao(a), c = li.querySelector('input');
  li.className = tom; c.checked = marcado(a); c.disabled = !!fila || !podeMarcar(a); li.querySelector('small').textContent = t;
  li.querySelector('.atos').innerHTML = fila ? '' : a.ruim?.codigo === 'senha' ? ato('senha', 'Digitar a senha') : (a.semTexto && !a.assinado ? ato('ocr', 'Fazer OCR') : '') + (a.feito && (temCopia(a) || a.md) ? ato('mostrar', 'Ver na pasta') : '');
}
function pinta(a) { const li = $('compFilas').querySelector(`li[data-id="${a.id}"]`); if (li) pintaLinha(a, li); }
function desenha() {
  for (const a of arqs) if (a.ruim?.codigo === 'senha' && a.det) a.ruim = null; // a senha foi dada em outra aba
  const l = linhas(); $('vazioComp').hidden = !!l.length; $('aperto').hidden = !l.length;
  if (!aberta) return;
  $('compFilas').replaceChildren(...l.map(linha)); [...$('compFilas').children].forEach((li, i) => pintaLinha(l[i], li));
  mostraOpcoes(); rodape(); preve();
}
/** Marcar de novo o que já foi feito é pedir outra vez. */
const marca = (a, v) => { a.vai = v; if (v) a.feito = a.semTexto = null; };
$('compFilas').addEventListener('change', e => { const a = daLinha(e.target.dataset.id); marca(a, e.target.checked); limpa(); pinta(a); mostraOpcoes(); rodape(); preve(); });
$('compTodos').onchange = () => { const v = $('compTodos').checked; limpa(); for (const a of linhas()) if (podeMarcar(a)) marca(a, v); desenha(); };
$('compFilas').addEventListener('click', async e => {
  const faz = e.target.closest('[data-faz]')?.dataset.faz; if (!faz) return;
  const a = daLinha(e.target.closest('li').dataset.id);
  if (faz === 'ocr') irPara('ocr', a);
  if (faz === 'mostrar') chama('mostrar', { id: (a.md ? a : a.leve).id }).catch(x => avisa('Não consegui mostrar', x.texto));
  if (faz === 'senha' && await pedeSenha(a)) desenha();
});

/* ---------- Agora, depois e o queijo ---------- */
function queijo(l) {
  const antes = l.reduce((s, a) => s + a.bytes, 0), calculados = l.filter(a => espera(a)?.depois !== undefined);
  // Quem ainda não foi calculado entra na proporção dos outros, desde que já se conheça a maior parte.
  const conhecido = calculados.reduce((s, a) => s + a.bytes, 0), previsto = calculados.reduce((s, a) => s + (op().cor === 'original' && !op().uniforme && !op().achatar ? Math.min(espera(a).depois, a.bytes) : espera(a).depois), 0);
  const pronto = balanco && !l.length, falta = l.some(a => !espera(a) && !longe(a)), f = pronto ? balanco.depois / balanco.antes : conhecido && (!falta || conhecido * 2 >= antes) ? previsto / conhecido : null;
  $('rotuloDepois').textContent = pronto ? 'Depois' : 'Depois, estimado';
  $('mbAntes').textContent = pronto ? mb(balanco.antes) : l.length ? mb(antes) : '—'; $('mbDepois').textContent = pronto ? mb(balanco.depois) : !l.length ? '—' : f === null ? (falta ? '…' : '—') : mb(antes * f);
  const larg = Math.min(1, Math.max(.06, f ?? 1)), corpo = MASCOTES[aj.mascote].desenho ? 62 : 0;
  $('peca').style.width = `calc((100% - ${corpo + 12}px) * ${larg})`; $('roedor').style.left = `calc((100% - ${corpo + 12}px) * ${larg} + 8px)`;
}
export function mascote() { const m = voz(); $('peca').innerHTML = QUEIJO + MORDIDA; $('roedor').innerHTML = m.desenho ? desenho(m) : ''; }

/* ---------- Rodapé ---------- */
/** Quando não cabe, qual é o próximo passo. */
const proximo = () => op().cor === 'pb' ? 'Divida o PDF em partes.' : op().cor === 'cinza' ? 'Tente preto e branco, ou divida o PDF em partes.' : 'Tente tons de cinza ou preto e branco.';
function rodape() {
  const todos = linhas(), l = todos.filter(marcado), c = l.filter(encolhe), podem = todos.filter(podeMarcar);
  $('compTodos').checked = !!podem.length && podem.every(marcado); $('compTodos').indeterminate = l.length > 0 && l.length < podem.length; $('compTodos').disabled = !!fila || !podem.length;
  $('compQuantos').textContent = plural(todos.length, 'arquivo', 'arquivos');
  $('compParar').hidden = $('compBarra').hidden = !fila; $('compIr').hidden = $('expMd').hidden = !!fila;
  if (fila) return andamento();
  queijo(c);
  const outra = uso.aba && uso.aba !== 'compactar', p = c.map(espera), sabe = p.length && p.every(Boolean), nada = sabe && op().nivel !== 'teto' && opcoes().modo === 'reduzir' && op().cor === 'original' && p.every(x => x.antes && !ganha(x));
  const feitas = todos.filter(a => temCopia(a) && !a.leve.hist.length);
  $('compIr').textContent = c.length ? `Compactar ${plural(c.length, 'arquivo', 'arquivos')}` : 'Compactar'; $('compIr').disabled = !c.length || !!outra; $('compIr').classList.toggle('agir', !!c.length || !feitas.length);
  $('compNomear').hidden = !feitas.length || !!c.length; $('compNomear').textContent = feitas.length > 1 ? 'Dar nome às cópias' : 'Dar nome à cópia';
  $('expMd').disabled = !l.length || !!outra;
  const naoCabem = p.filter(x => x?.coube === false).length;
  $('compTexto').textContent = outra ? 'Espere o OCR terminar para compactar.' : resumo ? resumo : !l.length ? 'Marque os arquivos que quer compactar.' : !c.length ? 'O arquivo assinado eu não compacto. O texto dele, posso exportar.'
    : naoCabem ? `${naoCabem === 1 ? 'Um arquivo não deve' : `${num(naoCabem)} arquivos não devem`} caber em ${num(op().teto)} MB. ${proximo()}`
    : nada ? 'Neste nível, o ganho seria pequeno. Tente um nível acima.' : 'O original fica intacto. A cópia aparece na mesma pasta, com “(compactado)” no nome.';
}
$('compNomear').onclick = () => { const a = linhas().find(x => temCopia(x) && !x.leve.hist.length); if (a) irPara('renomear', a.leve); };

function andamento() {
  const f = fila; f.p = Math.max(f.p, Math.min(1, (f.antes + (f.total ? f.prontas / f.total : 0) * f.peso) / f.soma));
  const oque = !f.total ? 'preparando' : f.md ? `página ${num(f.prontas)} de ${num(f.total)}` : (f.dpi && op().nivel === 'teto' ? `tentando ${num(f.dpi)} DPI, ` : '') + `imagem ${num(f.prontas)} de ${num(f.total)}`;
  const frase = (f.quantos > 1 ? `arquivo ${f.vez} de ${f.quantos}, ` : '') + oque + resta(f.p, f.comeco);
  $('compTexto').textContent = f.parando ? 'Parando…' : frase[0].toUpperCase() + frase.slice(1);
  $('compBarra').firstElementChild.style.width = f.p * 100 + '%'; $('compBarra').setAttribute('aria-valuenow', Math.round(f.p * 100));
  $('t-compactar').textContent = `Compactar ${Math.round(f.p * 100)}%`;
}
function avanco([prontas, total, dpi]) {
  if (!fila) return; if (fila.parando) chama('parar'); // o pedido chegou antes de este arquivo começar
  Object.assign(fila, { prontas, total, dpi }); andamento();
}
ouve('compactar', avanco); ouve('exportar', avanco);

/** O que aconteceu com um arquivo, em português. */
function conta(r) {
  const o = op(), teto = `${num(o.teto)} MB`;
  if (r.motivo === 'cabe') return [`Já cabe em ${teto}: tem ${mb(r.antes)}. Não criei cópia.`, 'bom'];
  if (r.motivo === 'igual') return [r.coube === false ? `Não cabe em ${teto} e não dá para diminuir mais. Não criei cópia. ${proximo()}` : 'Com essas opções, ele não fica menor. Não criei cópia.', 'ruim'];
  const t = [], igual = o.uniforme || o.achatar;
  t.push(r.coube === false ? `Não coube em ${teto}. A menor cópia que consegui tem ${mb(r.depois)}${r.dpi ? `, em ${r.dpi} DPI` : ''}. ${proximo()}`
    : r.depois < r.antes ? `Pronto: de ${mb(r.antes)} para ${mb(r.depois)}, ${Math.round((1 - r.depois / r.antes) * 100)}% menor.` : `Pronto, mas a cópia ficou maior: de ${mb(r.antes)} para ${mb(r.depois)}. É o preço das opções escolhidas.`);
  if (r.coube !== false && igual && r.dpi) t.push(r.dpi < o.dpi ? `Para caber, baixei de ${o.dpi} para ${r.dpi} DPI.` : `Páginas escaneadas em ${r.dpi} DPI.`);
  if (r.coube && !igual && r.dpi && r.dpi < 300) t.push(`Para caber, as imagens baixaram para ${r.dpi} DPI.`);
  if (r.abaixo && igual) t.push(`${paginas(r.abaixo)} já ${r.abaixo === 1 ? 'tinha' : 'tinham'} menos do que isso.`);
  if (r.intocadas) t.push(`${plural(r.intocadas, 'imagem especial ficou', 'imagens especiais ficaram')} como estava${r.intocadas === 1 ? '' : 'm'}.`);
  if (r.era_pdfa) t.push('O original é PDF/A, e a cópia pode não ser mais.');
  if (r.nome_encurtado) t.push('O nome da cópia foi encurtado para caber.');
  return [t.join(' '), r.coube === false ? 'ruim' : 'bom'];
}
/** [3, 5, 6, 7] vira "3 e 5 a 7". Com muitas, só o começo. */
function quais(n) {
  const g = []; for (const p of n) { const u = g.at(-1); if (u && u[1] === p - 1) u[1] = p; else g.push([p, p]); }
  const t = g.map(([a, b]) => a === b ? num(a) : b === a + 1 ? `${num(a)}, ${num(b)}` : `${num(a)} a ${num(b)}`); return t.length > 8 ? t.slice(0, 7).join(', ') + ' e outras' : listar(t);
}
function contaMd(r) {
  if (!r.nome) return ['Nenhuma página tem texto. Não criei o .md: faça o OCR antes.', 'ruim'];
  const n = r.sem_texto.length, t = [`Texto gravado em “${r.nome}”.`];
  if (n) t.push(`${n === 1 ? 'A página' : 'As páginas'} ${quais(r.sem_texto)} não ${n === 1 ? 'tem' : 'têm'} texto. O OCR resolve.`);
  if (r.nome_encurtado) t.push('O nome foi encurtado para caber.');
  return [t.join(' '), 'bom'];
}

/* ---------- Fila ---------- */
async function trabalha(l, md) {
  if (!l.length || fila || uso.aba) return;
  const peso = a => a.bytes || 1, o = opcoes(); let feitas = 0, falhas = 0;
  fila = { md, espera: [...l], agora: null, vez: 0, quantos: l.length, antes: 0, prontas: 0, total: 0, peso: 0, p: 0, soma: l.reduce((s, a) => s + peso(a), 0), comeco: Date.now() };
  limpa(); const soma = { antes: 0, depois: 0 }; mudaUso('compactar'); desenha(); if (!md) fala(voz().mordendo || '', true);
  while (fila.espera.length && !fila.parando) {
    const a = fila.agora = fila.espera.shift(); fila.vez++; fila.prontas = fila.total = 0; fila.peso = peso(a);
    if (!arqs.includes(a)) continue; // saiu da lista enquanto esperava
    a.md = false; a.semTexto = null; pinta(a); andamento(); $('compFilas').querySelector(`li[data-id="${a.id}"]`)?.scrollIntoView({ block: 'nearest' });
    try {
      const r = await (md ? chama('exportar_md', { id: a.id }) : chama('compactar', { id: a.id, opcoes: o })); a.nuvem = false; fila.agora = null;
      if (md) { a.feito = contaMd(r); a.md = !!r.nome; a.semTexto = r.sem_texto.length || null; if (r.nome) feitas++; else falhas++; }
      else { a.feito = conta(r); if (r.arquivo) { feitas++; soma.antes += r.antes; soma.depois += r.depois; a.leve = entraCopia(r.arquivo, a, true); } if (r.coube === false || r.motivo === 'igual') falhas++; }
    } catch (e) {
      a.feito = [e.codigo === 'cancelado' ? 'Cancelado. Nada mudou.' : e.texto, e.codigo === 'cancelado' ? '' : 'ruim'];
      if (e.codigo === 'assinado') a.assinado = true;
      if (e.codigo === 'senha') { a.ruim = e; a.feito = null; }
      if (e.codigo !== 'cancelado') falhas++;
      if (e.codigo === 'disco') fila.parando = true;
    }
    a.vai = md && !a.ruim; fila.antes += peso(a); fila.prontas = 0; fila.agora = null; pinta(a);
  }
  const parou = fila.parando; fila = null; $('t-compactar').textContent = 'Compactar'; if (soma.antes) balanco = soma; mudaUso(null);
  resumo = [parou ? 'Parei.' : 'Terminei.', md ? (feitas ? `${plural(feitas, 'arquivo .md criado', 'arquivos .md criados')}, na mesma pasta do original.` : 'Nenhum .md criado.') : feitas ? `${plural(feitas, 'cópia criada', 'cópias criadas')}, na mesma pasta do original.` : 'Nenhuma cópia criada.', falhas ? 'Veja os avisos na lista.' : ''].filter(Boolean).join(' ');
  desenha(); if (aberta || feitas) fala(parou ? 'Parei. Os originais estão como estavam.' : !feitas ? 'Nada mudou nos seus arquivos.' : md ? 'Texto exportado. Ele abre em qualquer editor.' : falhas ? 'Mordi o que pude. Veja os avisos na lista.' : voz().mordido || '', true);
}
$('compIr').onclick = () => trabalha(linhas().filter(encolhe), false);
$('expMd').onclick = () => trabalha(linhas().filter(marcado), true);
$('compParar').onclick = () => { if (!fila) return; fila.parando = true; $('compParar').disabled = true; andamento(); chama('parar').finally(() => { $('compParar').disabled = false; }); };

/* ---------- Ligação com o resto ---------- */
export function prepara(ir) { irPara = ir; }
export function mostra(on) { aberta = on; if (on) desenha(); }
export const dicas = () => {
  if (fila) return ['Pode usar as outras abas enquanto eu trabalho.'];
  if (!linhas().length) return ['Quanto mais eu mordo, mais leve fica o arquivo. E menos nítida a imagem.'];
  return ['Quanto mais eu mordo, mais leve fica o arquivo. E menos nítida a imagem.', 'Diga o teto em MB, e eu procuro a melhor qualidade que cabe nele.', 'Páginas de scanners diferentes? Deixo todas no mesmo DPI.', 'Quer só o texto? O botão “Exportar em .md” grava tudo num arquivo que qualquer editor abre.'];
};
document.addEventListener('lista', desenha); document.addEventListener('uso', () => { if (aberta) rodape(); });
