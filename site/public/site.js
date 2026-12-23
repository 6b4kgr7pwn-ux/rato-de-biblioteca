// Comportamento do site: seção pela âncora do endereço, assistente com falas e menu Iniciar.
const FALAS = {
  rato: ['Oi! Me dê um PDF bagunçado que eu arrumo.', 'Dois-pontos o OneDrive recusa. Eu troco por hífen.', 'Rato educado não deixa migalha.', 'De graça! Cobrar como, se rato não tem bolso?', 'Mensalidade? Só se for em queijo. Brincadeira.'],
  disco: ['Um vírgula quarenta e quatro megabytes de pura disposição.', 'No meu tempo, PDF grande vinha em doze disquetes.', 'Salve. E depois salve de novo.', 'De graça? Eu já vinha de brinde em revista.', 'Não aceito cheque. Nem sei onde guardaria.'],
  traca: ['Nham. Lá se vão uns megabytes.', 'Só como o que sobra. O texto fica.', 'Livro bom a gente não morde. Quase nunca.', 'De graça, sim. Já me pago em megabytes.', 'Cobrar? Trabalho por comida.'],
  gallus: ['Exactement, Maître. Um nome para cada arquivo.', 'Le mot juste: “pesquisável”.', 'Confira o ano. Bien plaidé só depois.', 'De graça? Ici, sem honorários.', 'Pro bono, Maître. Le mot juste.']
};
const IMAGEM = { rato: 'icone.svg', disco: 'disquete.svg', traca: 'traca.svg', gallus: 'gallus.svg' };
const NOMES = { rato: 'o ratinho', disco: 'a disquete', traca: 'a traça', gallus: 'o Maître' };
const ORDEM = ['rato', 'disco', 'traca', 'gallus'];
const SECOES = ['inicio', 'assistentes', 'sobre'];
const estado = { quem: 'rato', n: 0, pronto: false, aberto: false, viuMenu: false };
const $ = (s) => document.querySelector(s);
const $$ = (s) => document.querySelectorAll(s);

function secaoAtual() {
  const h = location.hash.slice(1);
  return SECOES.includes(h) ? h : 'inicio';
}

function desenhar() {
  const sec = secaoAtual();
  for (const s of $$('section[data-sec]')) s.hidden = s.dataset.sec !== sec;
  for (const a of $$('a[data-sec]')) a.setAttribute('aria-current', a.dataset.sec === sec ? 'page' : 'false');

  const { quem, n, pronto, aberto, viuMenu } = estado;
  const tem = quem !== 'nenhum';
  $('[data-assistente]').hidden = !tem;
  if (tem) {
    $('[data-mascote]').src = IMAGEM[quem];
    $('[data-fala]').textContent = FALAS[quem][n % FALAS[quem].length];
  }
  const prox = tem ? ORDEM[(ORDEM.indexOf(quem) + 1) % ORDEM.length] : 'rato';
  $('[data-chamar]').textContent = 'Chamar ' + NOMES[prox];
  $('[data-chamar]').dataset.prox = prox;

  $('[data-arquivo]').textContent = pronto ? 'SILVA, Maria. Obrigações - estudo introdutório. 2020.pdf' : 'scan_0047.pdf';
  $('[data-detalhe]').textContent = pronto ? '6 MB · texto pesquisável' : '38 MB · só imagem, sem busca de texto';
  $('[data-a="roer"]').textContent = pronto ? 'Desfazer' : 'Roer este arquivo';

  $('#iniciar').hidden = !aberto;
  $('[data-a="abrir"]').setAttribute('aria-expanded', aberto);
  $('[data-dica]').hidden = viuMenu || aberto;
}

function chamar(q) {
  Object.assign(estado, { quem: q, n: 0, aberto: false });
  if (secaoAtual() !== 'inicio') location.hash = ''; else desenhar();
}

document.addEventListener('click', (ev) => {
  const b = ev.target.closest('[data-a], [data-chama], a[data-sec]');
  if (!b) { if (estado.aberto && !ev.target.closest('#iniciar')) { estado.aberto = false; desenhar(); } return; }
  if (b.dataset.chama) return chamar(b.dataset.chama);
  if (b.dataset.sec) { estado.aberto = false; if (b.dataset.sec === 'inicio') { ev.preventDefault(); history.pushState(null, '', location.pathname + location.search); } return desenhar(); }
  const a = b.dataset.a;
  if (a === 'abrir') Object.assign(estado, { aberto: !estado.aberto, viuMenu: true });
  if (a === 'alternar') return chamar(b.dataset.prox);
  if (a === 'dica') estado.n++;
  if (a === 'roer') estado.pronto = !estado.pronto;
  desenhar();
});
document.addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape' && estado.aberto) { estado.aberto = false; desenhar(); $('[data-a="abrir"]').focus(); }
});
addEventListener('hashchange', desenhar);
addEventListener('popstate', desenhar);
const hora = () => { $('#hora').textContent = new Date().toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }); };
desenhar(); hora(); setInterval(hora, 15000);
