// a mesma página serve em português e em francês: o idioma vem do <html lang>
const FR = document.documentElement.lang === 'fr';
class Pagina {
  state = { aba: 0, pronto: false, n: 0, quem: 'rato', aberto: false, copiado: '', baixou: '', aviso: false };
  setState(n) { Object.assign(this.state, n); desenhar(); }
  renderVals() {
    const { aba, pronto, n, quem, aberto, copiado, baixou, aviso } = this.state;
    const F = FR ? {
      rato: [['Salut ! Donne-moi un PDF en vrac, je le range.', 'OneDrive refuse les deux-points. Je les remplace par un tiret.', 'Un rat bien élevé ne laisse pas de miettes.'], ['Gratuit ! Comment faire payer quand on n’a pas de poches ?', 'Un abonnement ? En fromage, à la rigueur ! Où est mon roquefort ?']],
      disco: [['Un virgule quarante-quatre mégaoctets de pure bonne volonté.', 'De mon temps, un gros PDF tenait sur douze disquettes.', 'Enregistrez. Puis enregistrez encore.'], ['Gratuit ? Moi, j’étais offerte avec les magazines.', 'Pas de chèque. Une image, c’est trop lourd pour ma mémoire !']],
      traca: [['Miam. Encore quelques mégaoctets en moins.', 'Je ne mange que le superflu. Le texte reste.', 'Un bon livre, on ne le grignote pas. On le dévore !'], ['Gratuit ! L’argent, très peu pour moi : les billets, c’est dur à mâcher.', 'Payer ? J’ai déjà dîné de trois préfaces et d’un erratum.']],
      gallus: [['Exactement, Maître. Un nom pour chaque fichier.', 'Le mot juste : « interrogeable ».', 'Vérifiez l’année. Ensuite seulement, bien plaidé.'], ['Gratuit ? Ici, point d’honoraires.', 'Pro bono, Maître. Le mot juste.']]
    } : {
      rato: [['Oi! Me dê um PDF bagunçado que eu arrumo.', 'Dois-pontos o OneDrive recusa. Eu troco por hífen.', 'Rato educado não deixa migalha.'], ['De graça! Cobrar como, se rato não tem bolso?', 'Mensalidade? Só se for em queijo! Cadê meu roquefort?']],
      disco: [['Um vírgula quarenta e quatro megabytes de pura disposição.', 'No meu tempo, PDF grande vinha em doze disquetes.', 'Salve. E depois salve de novo.'], ['De graça? Eu já vinha de brinde em revista.', 'Não aceito cheque. Imagem é grande demais para a minha memória!']],
      traca: [['Nham. Lá se vão uns megabytes.', 'Só como o que sobra. O texto fica.', 'Livro bom a gente não morde. A gente devora!'], ['De graça! Dinheiro eu dispenso: cédula é dura de mastigar.', 'Cobrar? Já jantei três prefácios e uma errata.']],
      gallus: [['Exactement, Maître. Um nome para cada arquivo.', 'Le mot juste: “pesquisável”.', 'Confira o ano. Bien plaidé só depois.'], ['De graça? Ici, sem honorários.', 'Pro bono, Maître. Le mot juste.']]
    };
    const [falas, piadas] = F[quem] || F.rato;
    const ordem = ['rato', 'disco', 'traca', 'gallus'];
    const prox = ordem[(ordem.indexOf(quem) + 1) % ordem.length];
    const nomes = FR ? { rato: 'le petit Rat', disco: 'la Disquette', traca: 'la Mite', gallus: 'le Maître' } : { rato: 'o ratinho', disco: 'a disquete', traca: 'a traça', gallus: 'o Maître' };
    // na aba Downloads, o ratinho alterna quatro frases e cada assistente tem a sua
    const baixando = FR ? {
      rato: ['« Pour Mac et pour Windows. » Ça tourne même sur le vieux PC de la bibliothèque municipale.', 'Ni inscription, ni numéro de sécu, ni nom de jeune fille de ma mère. Je ne m’en souviens même pas : nous étions 47 dans la portée.', 'Pas de petits caractères. Je les ai rongés.', 'L’installation prend moins de temps que de retrouver l’article que vous jurez avoir enregistré.'],
      disco: ['La version Mac pèse 29 Mo, soit vingt comme moi. J’appelle déjà les cousines.'],
      traca: ['Téléchargez tranquillement. Je suis au milieu d’un chapitre. Littéralement.'],
      gallus: ['Ni file d’attente, ni ticket, ni « revenez demain ». Très chic.']
    } : {
      rato: ['“Tem para Mac e para Windows”. Roda até naquele Positivo velho de biblioteca.', 'Não peço cadastro, CPF nem nome da mãe. Nem eu lembro o da minha: éramos 47 na ninhada.', 'Não tem letra miúda. Eu roí.', 'Instalar leva menos tempo que achar aquele artigo que você jura que salvou.'],
      disco: ['A versão de Mac pesa 29 MB, ou vinte de mim. Já estou ligando para os primos.'],
      traca: ['Pode baixar com calma. Eu estou no meio de um capítulo. Literalmente.'],
      gallus: ['Sem fila, sem senha e sem “volte amanhã”. Très chic.']
    };
    // depois do clique em baixar, cada assistente agradece com uma frase só
    const baixado = FR ? {
      rato: ['Téléchargé ? Il n’y a plus qu’à l’ouvrir. S’il reste un bout de fromage, j’accepte le Pix.'],
      disco: ['Voilà. De mon temps, il fallait tout l’après-midi et douze comme moi.'],
      traca: ['Téléchargé ? Je vous remercie en mégaoctets. Vous, si le cœur vous en dit, en Pix.'],
      gallus: ['Merci, Maître. C’est pro bono, mais un pourboire n’a jamais offensé personne.']
    } : {
      rato: ['Baixou? Agora é só abrir. Se sobrar um queijinho, aceito Pix.'],
      disco: ['Pronto. No meu tempo, isso levava a tarde inteira e doze de mim.'],
      traca: ['Baixou? Eu agradeço em megabytes. Você, se quiser, em Pix.'],
      gallus: ['Merci, Maître. É pro bono, mas gorjeta não ofende.']
    };
    const balao = aba === 7 ? (baixou ? baixado[quem] || baixado.rato : baixando[quem] || baixando.rato) : aba === 2 ? piadas : falas;
    const chama = (q) => () => this.setState({ quem: q, n: 0, aba: 0, aberto: false });
    const ir = (i) => () => this.setState({ aba: i, n: 0, aberto: false, copiado: '', aviso: false });
    return {
      menu: ['Início', 'Como funciona', 'Por que é de graça?', 'Assistentes', 'Leia-me', 'Por dentro', 'Apoie o projeto', 'Downloads'].map((nome, i) => ({ nome, atual: aba === i ? 'page' : 'false', ir: ir(i) })),
      inicio: aba === 0, como: aba === 1, graca: aba === 2, assist: aba === 3, notas: aba === 4, dentro: aba === 5, apoie: aba === 6, baixar: aba === 7, copiado,
      aviso, denovo: baixou, fecharAviso: () => this.setState({ aviso: false }),
      copiar: () => {
        const falhou = () => this.setState({ copiado: FR ? 'Sélectionnez le code ci-dessous et copiez-le.' : 'Selecione o código abaixo e copie.' });
        try { navigator.clipboard.writeText('00020126870014br.gov.bcb.pix0136c3e5b378-3238-4b73-8d64-bc9d4a0cd2980225Doacao Rato de Biblioteca5204000053039865802BR5916Bernardo Accioli6014RIO DE JANEIRO62200516RATODEBIBLIOTECA63049117').then(() => this.setState({ copiado: FR ? 'Code copié.' : 'Código copiado.' }), falhou); } catch { falhou(); }
      },
      aberto, abrir: () => this.setState({ aberto: !aberto }),
      rato: quem === 'rato', disco: quem === 'disco', traca: quem === 'traca', gallus: quem === 'gallus', comAssistente: quem !== 'nenhum',
      chamaRato: chama('rato'), chamaDisco: chama('disco'), chamaTraca: chama('traca'), chamaGallus: chama('gallus'), chamaNada: chama('nenhum'),
      chamar: (FR ? 'Appeler ' : 'Chamar ') + nomes[prox],
      alternar: chama(prox),
      fala: balao[n % balao.length], dica: () => this.setState({ n: (n + 1) % balao.length }),
      home: ir(0), leiame: ir(4),
      arquivo: FR ? (pronto ? 'ASSIS, Machado de. Mémoires posthumes de Brás Cubas - édition spéciale rongée par les vers (et par le petit rat). 1881.pdf' : 'scan_0047.pdf') : pronto ? 'ASSIS, Machado de. Memórias póstumas de Brás Cubas - edição especial roída pelos vermes (e pelo ratinho). 1881.pdf' : 'scan_0047.pdf',
      detalhe: FR ? (pronto ? '6 Mo · texte interrogeable' : '38 Mo · image seule, sans recherche possible dans le texte') : pronto ? '6 MB · texto pesquisável' : '38 MB · só imagem, sem busca de texto',
      acao: FR ? (pronto ? 'Annuler' : 'Ronger ce fichier') : pronto ? 'Desfazer' : 'Roer este arquivo',
      roer: () => this.setState({ pronto: !pronto })
    };
  }
}

const pagina = new Pagina();
let vals;
function desenhar() {
  vals = pagina.renderVals();
  document.body.dataset.abaAtual = pagina.state.aba;
  document.querySelector('.queijo').classList.toggle('roido', pagina.state.pronto);
  for (const e of document.querySelectorAll('[data-se]')) e.hidden = !vals[e.dataset.se];
  for (const e of document.querySelectorAll('[data-t]')) e.textContent = vals[e.dataset.t];
  for (const e of document.querySelectorAll('[data-aba]')) e.setAttribute('aria-current', vals.menu[e.dataset.aba].atual);
  document.querySelector('[data-a="abrir"]').setAttribute('aria-expanded', vals.aberto);
  if (vals.denovo) for (const l of document.querySelectorAll('[data-link="denovo"]')) l.href = vals.denovo;
}
document.addEventListener('click', (ev) => {
  // o download segue normalmente; um instante depois, a aba mostra o aviso e o convite ao Pix
  const baixa = ev.target.closest('a.baixa');
  if (baixa) {
    setTimeout(() => {
      // a janela do Pix aparece só na primeira vez em que a pessoa baixa
      let visto = false;
      try { visto = localStorage.getItem('rato-aviso-visto') === '1'; localStorage.setItem('rato-aviso-visto', '1'); } catch {}
      pagina.setState({ baixou: baixa.href, n: 0, aviso: !visto });
      if (!visto) document.querySelector('[data-ok]').focus();
    }, 800);
    return;
  }
  const b = ev.target.closest('[data-a], [data-ir]');
  if (!b) return;
  (b.dataset.a ? vals[b.dataset.a] : vals.menu[b.dataset.ir].ir)();
  // no celular, quem troca de seção volta ao alto da página
  if (b.dataset.ir || b.dataset.a?.startsWith('chama')) window.scrollTo(0, 0);
});
document.addEventListener('keydown', (ev) => {
  if (ev.key === 'Escape' && (pagina.state.aberto || pagina.state.aviso)) pagina.setState({ aberto: false, aviso: false });
});
const hora = () => { document.getElementById('hora').textContent = new Date().toLocaleTimeString(FR ? 'fr-FR' : 'pt-BR', { hour: '2-digit', minute: '2-digit' }); };
desenhar(); hora(); setInterval(hora, 15000);
// na aba Downloads a fala troca sozinha (quem pede menos movimento troca clicando no rato)
setInterval(() => {
  if (pagina.state.aba === 7 && !pagina.state.aberto && !matchMedia('(prefers-reduced-motion: reduce)').matches) vals.dica();
}, 6000);
