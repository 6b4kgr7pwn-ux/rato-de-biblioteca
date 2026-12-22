/* O que as várias partes da tela usam em conjunto. */
export const $ = id => document.getElementById(id);
export const esc = s => String(s ?? '').replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
export const plural = (n, um, varios) => `${n.toLocaleString('pt-BR')} ${n === 1 ? um : varios}`;

/** Preferências da pessoa. Ficam em ajustes.json, na pasta do app. */
export const aj = { mascote: 'rato', modelo: 'medio', limiteNome: ABNT.PADRAO.limiteNome, maxAutores: ABNT.PADRAO.maxAutores, compostos: ABNT.PADRAO.compostos.join('\n') };

/** Uma frase por vez, no balão do assistente. */
export function fala(texto, pula) {
  $('fala').textContent = texto;
  if (pula) { $('boneco').classList.remove('pula'); void $('boneco').offsetWidth; $('boneco').classList.add('pula'); }
}

/** Pergunta numa caixa por cima da tela. Devolve o valor do botão, ou null se a pessoa fechar com Esc. */
export function pergunta(titulo, corpo, botoes) {
  const d = $('dialogo');
  $('dTitulo').textContent = titulo;
  $('dCorpo').innerHTML = corpo;
  $('dBotoes').innerHTML = botoes.map(([t, v, agir]) => `<button type="button" value="${v}" ${agir ? 'class="agir" autofocus' : ''}>${esc(t)}</button>`).join('');
  return new Promise(ok => {
    let valor = null;
    $('dBotoes').onclick = e => { const b = e.target.closest('button'); if (b) { valor = b.value; d.close(); } };
    d.onclose = () => ok(valor);
    d.showModal();
  });
}
export const avisa = (titulo, texto) => pergunta(titulo, `<p>${esc(texto)}</p>`, [['Entendi', 'ok', true]]);
