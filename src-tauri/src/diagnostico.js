// Entra só na versão de desenvolvimento. Repete no terminal o que apareceria no console da página.
(() => {
  const manda = t => window.__TAURI_INTERNALS__.invoke('diagnostico', { mensagem: String(t) });
  addEventListener('error', e => manda('ERRO ' + (e.message || 'não carregou: ' + (e.target.src || e.target.href))), true);
  addEventListener('unhandledrejection', e => manda('ERRO promessa: ' + e.reason));
  addEventListener('securitypolicyviolation', e => manda(`ERRO CSP ${e.violatedDirective}: ${e.blockedURI} ${e.sourceFile}:${e.lineNumber}`));
  for (const n of ['error', 'warn']) { const f = console[n]; console[n] = (...a) => { manda((n === 'error' ? 'ERRO ' : 'aviso ') + a.join(' ')); f(...a); }; }
  addEventListener('load', async () => {
    await document.fonts.ready;
    const fontes = [...document.fonts].filter(f => f.status === 'loaded').map(f => f.family.replace(/"/g, ''));
    manda(`carregou ${location.href} | sistema ${document.documentElement.dataset.sistema} | fontes ${[...new Set(fontes)].join(', ')} | copiar ${!!navigator.clipboard} | linhas ${document.querySelectorAll('#filas tbody tr').length}`);
  });
})();
