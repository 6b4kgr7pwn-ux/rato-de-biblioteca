/* A única ligação da tela com o resto do app. Fora dele (página aberta num navegador), não há o que chamar. */
const T = window.__TAURI__;

/** Pede algo ao Rust. Os erros chegam sempre como { codigo, texto }, com o texto em português. */
export async function chama(comando, dados) {
  try { return await T.core.invoke(comando, dados); }
  catch (e) { throw e?.texto ? e : { codigo: 'outro', texto: 'Algo falhou no app: ' + (e?.message ?? e) }; }
}
export const ouve = (aviso, faz) => T?.event.listen(aviso, e => faz(e.payload));
export const janela = T?.window.getCurrentWindow();
