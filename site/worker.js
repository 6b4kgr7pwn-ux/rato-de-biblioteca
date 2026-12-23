// Um endereço só: o antigo e o "www" encaminham para ratodebiblioteca.com.br.
const CASA = 'ratodebiblioteca.com.br';
const OUTROS = new Set(['ratodebiblioteca.bernardoaccioli.com.br', 'www.ratodebiblioteca.com.br']);

export default {
  fetch(pedido, env) {
    const url = new URL(pedido.url);
    if (!OUTROS.has(url.hostname)) return env.ASSETS.fetch(pedido);
    url.protocol = 'https:';
    url.hostname = CASA;
    return Response.redirect(url.href, 301);
  }
};
