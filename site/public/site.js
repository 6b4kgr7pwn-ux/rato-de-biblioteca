class Pagina {
  state = { aba: 0, pronto: false, n: 0, quem: 'rato', aberto: false };
  setState(n) { Object.assign(this.state, n); desenhar(); }
  renderVals() {
    const { aba, pronto, n, quem, aberto } = this.state;
    const F = {
      rato: [['Oi! Me dê um PDF bagunçado que eu arrumo.', 'Dois-pontos o OneDrive recusa. Eu troco por hífen.', 'Rato educado não deixa migalha.'], ['De graça! Cobrar como, se rato não tem bolso?', 'Mensalidade? Só se for em queijo. Brincadeira.']],
      disco: [['Um vírgula quarenta e quatro megabytes de pura disposição.', 'No meu tempo, PDF grande vinha em doze disquetes.', 'Salve. E depois salve de novo.'], ['De graça? Eu já vinha de brinde em revista.', 'Não aceito cheque. Nem sei onde guardaria.']],
      traca: [['Nham. Lá se vão uns megabytes.', 'Só como o que sobra. O texto fica.', 'Livro bom a gente não morde. Quase nunca.'], ['De graça, sim. Já me pago em megabytes.', 'Cobrar? Trabalho por comida.']],
      gallus: [['Exactement, Maître. Um nome para cada arquivo.', 'Le mot juste: “pesquisável”.', 'Confira o ano. Bien plaidé só depois.'], ['De graça? Ici, sem honorários.', 'Pro bono, Maître. Le mot juste.']]
    };
    const [falas, piadas] = F[quem] || F.rato;
    const ordem = ['rato', 'disco', 'traca', 'gallus'];
    const prox = ordem[(ordem.indexOf(quem) + 1) % ordem.length];
    const nomes = { rato: 'o ratinho', disco: 'a disquete', traca: 'a traça', gallus: 'o Maître' };
    const balao = aba === 2 ? piadas : falas;
    const chama = (q) => () => this.setState({ quem: q, n: 0, aba: 0, aberto: false });
    const ir = (i) => () => this.setState({ aba: i, n: 0, aberto: false });
    return {
      menu: ['Início', 'Como funciona', 'Por que é de graça?', 'Assistentes', 'Leia-me'].map((nome, i) => ({ nome, atual: aba === i ? 'page' : 'false', ir: ir(i) })),
      inicio: aba === 0, como: aba === 1, graca: aba === 2, assist: aba === 3, notas: aba === 4,
      aberto, abrir: () => this.setState({ aberto: !aberto }),
      rato: quem === 'rato', disco: quem === 'disco', traca: quem === 'traca', gallus: quem === 'gallus', comAssistente: quem !== 'nenhum',
      chamaRato: chama('rato'), chamaDisco: chama('disco'), chamaTraca: chama('traca'), chamaGallus: chama('gallus'), chamaNada: chama('nenhum'),
      chamar: 'Chamar ' + nomes[prox],
      alternar: chama(prox),
      fala: balao[n % balao.length], dica: () => this.setState({ n: (n + 1) % balao.length }),
      home: ir(0), leiame: ir(4),
      arquivo: pronto ? 'SILVA, Maria. Obrigações - estudo introdutório. 2020.pdf' : 'scan_0047.pdf',
      detalhe: pronto ? '6 MB · texto pesquisável' : '38 MB · só imagem, sem busca de texto',
      acao: pronto ? 'Desfazer' : 'Roer este arquivo',
      roer: () => this.setState({ pronto: !pronto })
    };
  }
}

const pagina = new Pagina();
let vals;
function desenhar() {
  vals = pagina.renderVals();
  for (const e of document.querySelectorAll('[data-se]')) e.hidden = !vals[e.dataset.se];
  for (const e of document.querySelectorAll('[data-t]')) e.textContent = vals[e.dataset.t];
  for (const e of document.querySelectorAll('[data-aba]')) e.setAttribute('aria-current', vals.menu[e.dataset.aba].atual);
  document.querySelector('[data-a="abrir"]').setAttribute('aria-expanded', vals.aberto);
}
document.addEventListener('click', (ev) => {
  const b = ev.target.closest('[data-a], [data-ir]');
  if (b) (b.dataset.a ? vals[b.dataset.a] : vals.menu[b.dataset.ir].ir)();
});
document.addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape' && pagina.state.aberto) pagina.setState({ aberto: false });
});
const hora = () => { document.getElementById('hora').textContent = new Date().toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }); };
desenhar(); hora(); setInterval(hora, 15000);
