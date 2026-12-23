/* O que as várias partes da tela usam em conjunto. */
export const $ = id => document.getElementById(id);
export const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
export const plural = (n, um, varios) => `${n.toLocaleString('pt-BR')} ${n === 1 ? um : varios}`;

/** Preferências da pessoa. Ficam em ajustes.json, na pasta do app. */
export const aj = { mascote: 'rato', modelo: 'medio', limiteNome: ABNT.PADRAO.limiteNome, maxAutores: ABNT.PADRAO.maxAutores, compostos: ABNT.PADRAO.compostos.join('\n'), idiomas: ['por'], pular: true, endireitar: true, leitor: 'auto', compactar: { nivel: 'recomendada', teto: 5, uniforme: false, achatar: false, dpi: 200, cor: 'original' }, perfis: [] };

/** Só uma tarefa por vez no app inteiro. Aqui fica qual aba está trabalhando, para as outras esperarem. */
export const uso = { aba: null };
export function mudaUso(aba) { uso.aba = aba; document.dispatchEvent(new Event('uso')); }

/** 1 MB é 1.000.000 de bytes, a leitura mais segura para limite de tribunal. */
export const mb = b => b < 1e6 ? Math.max(1, Math.round(b / 1000)).toLocaleString('pt-BR') + ' KB' : (b / 1e6).toLocaleString('pt-BR', { maximumFractionDigits: b < 1e7 ? 2 : 1 }) + ' MB';
/** Quanto falta, por alto. `p` é a parte feita, de 0 a 1. Vazio enquanto não dá para saber. */
export function resta(p, comeco) {
  const passou = (Date.now() - comeco) / 1000, falta = p > 0 ? passou / p * (1 - p) : 0;
  return passou < 6 || p < .02 || falta < 5 ? '' : falta < 90 ? `, faltam uns ${Math.max(10, Math.round(falta / 10) * 10)} segundos` : `, faltam uns ${plural(Math.round(falta / 60), 'minuto', 'minutos')}`;
}

/** Uma frase por vez, no balão do assistente. */
export function fala(texto, pula) {
  $('fala').textContent = texto;
  if (pula) { $('boneco').classList.remove('pula'); void $('boneco').offsetWidth; $('boneco').classList.add('pula'); }
}

/** Pergunta numa caixa por cima da tela. Devolve o valor do botão, ou null se a pessoa fechar com Esc.
    Com `le`, o botão amarelo devolve o que `le` disser, e os outros, null. Uma pergunta espera a outra terminar. */
let anterior = Promise.resolve();
export function pergunta(...p) { const esta = anterior.then(() => mostra(...p)); anterior = esta.catch(() => {}); return esta; }
function mostra(titulo, corpo, botoes, le) {
  const d = $('dialogo');
  $('dTitulo').textContent = titulo;
  $('dCorpo').innerHTML = corpo;
  $('dBotoes').innerHTML = botoes.map(([t, v, agir]) => `<button type="button" value="${v}" ${agir ? 'class="agir" autofocus' : ''}>${esc(t)}</button>`).join('');
  return new Promise(ok => {
    let valor = null;
    $('dBotoes').onclick = e => { const b = e.target.closest('button'); if (b) { valor = !le ? b.value : b.className === 'agir' ? le() : null; d.close(); } };
    d.onkeydown = e => { if (e.key === 'Enter' && /^(password|text)$/.test(e.target.type)) { e.preventDefault(); $('dBotoes').querySelector('.agir').click(); } };
    d.onclose = () => ok(valor);
    d.showModal(); $('dCorpo').querySelector('input[type=password],input[type=text]')?.focus();
  });
}
export const avisa = (titulo, texto) => pergunta(titulo, `<p>${esc(texto)}</p>`, [['Entendi', 'ok', true]]);
