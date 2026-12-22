/* Marca o sistema antes de a página ser desenhada, para a barra já nascer no costume de cada um. */
document.documentElement.dataset.sistema = /Windows/.test(navigator.userAgent) ? 'win' : 'mac';
