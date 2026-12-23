/* Motor de nomes de arquivo segundo a lógica da ABNT NBR 6023, adaptada ao OneDrive.
   Sem dependências, sem rede, sem I.A. Funciona no navegador (globalThis.ABNT) e no Node (require). */
(function (raiz) {
  'use strict';

  const PARTICULAS = /^(da|das|de|del|della|der|di|do|dos|du|e|la|le|van|von|y)$/i;
  const SUFIXOS = /^(filho|filha|júnior|junior|jr\.?|neto|neta|sobrinho|sobrinha)$/i;
  const RESERVADOS = /^(con|prn|aux|nul|com[0-9]|lpt[0-9]|\.lock|desktop\.ini|desktop)$/i;

  const PADRAO = {
    maxAutores: 3,          // NBR 6023: até três autores, todos; acima disso, o primeiro + et al.
    compostos: ['Bodin de Moraes', 'Villas Bôas Cueva'],
    limiteNome: 180,        // nome completo, com a extensão
    limiteNuvem: 400,       // OneDrive: caminho inteiro
    limiteWindows: 260,     // Explorador de Arquivos
    reservaNuvem: 60,       // estimativa do prefixo do OneDrive corporativo (/personal/usuario_dominio/Documents/)
    reservaWindows: 40,     // estimativa de C:\Users\usuario\OneDrive\
    extensao: '.pdf'
  };

  /* `principais` são os dados que mais identificam o documento. O app avisa quando faltam, mas nenhum é obrigatório:
     o que a pessoa não sabe fica fora do nome. */
  const TIPOS = {
    livro: {
      nome: 'Livro inteiro',
      campos: [['autores', 'Autores'], ['titulo', 'Título'], ['subtitulo', 'Subtítulo'], ['edicao', 'Edição'],
        ['cidade', 'Cidade'], ['editora', 'Editora'], ['ano', 'Ano']],
      principais: ['autores', 'titulo', 'ano']
    },
    capitulo: {
      nome: 'Capítulo de livro',
      campos: [['autores', 'Autores do capítulo'], ['titulo', 'Título do capítulo'], ['subtitulo', 'Subtítulo'],
        ['orgs', 'Organizadores'], ['livro', 'Título do livro'], ['livroSubtitulo', 'Subtítulo do livro'],
        ['edicao', 'Edição'], ['cidade', 'Cidade'], ['editora', 'Editora'], ['ano', 'Ano'], ['paginas', 'Páginas']],
      principais: ['autores', 'titulo', 'livro', 'ano']
    },
    artigo: {
      nome: 'Artigo de periódico',
      campos: [['autores', 'Autores'], ['titulo', 'Título'], ['subtitulo', 'Subtítulo'], ['revista', 'Periódico'],
        ['cidade', 'Cidade'], ['volume', 'Volume'], ['numero', 'Número'], ['paginas', 'Páginas'],
        ['periodo', 'Meses'], ['ano', 'Ano']],
      principais: ['autores', 'titulo', 'ano']
    },
    tese: {
      nome: 'Tese, dissertação ou TCC',
      campos: [['autores', 'Autor'], ['titulo', 'Título'], ['subtitulo', 'Subtítulo'], ['trabalho', 'Trabalho'],
        ['programa', 'Curso'], ['faculdade', 'Faculdade'], ['instituicao', 'Universidade'], ['cidade', 'Cidade'], ['ano', 'Ano']],
      principais: ['autores', 'titulo', 'ano']
    },
    legislacao: {
      nome: 'Legislação',
      campos: [['jurisdicao', 'Jurisdição'], ['norma', 'Norma e número'], ['data', 'Data'],
        ['apelido', 'Ementa ou nome usual'], ['publicacao', 'Publicação']],
      principais: ['jurisdicao', 'norma', 'data']
    },
    jurisprudencia: {
      nome: 'Jurisprudência',
      campos: [['jurisdicao', 'Jurisdição'], ['tribunal', 'Tribunal'], ['orgao', 'Órgão julgador'],
        ['caso', 'Classe e número'], ['tema', 'Tema'], ['relator', 'Relator'], ['data', 'Data do julgamento']],
      principais: ['tribunal', 'caso', 'data']
    },
    peca: {
      nome: 'Peça ou contrato',
      campos: [['especie', 'Espécie'], ['partes', 'Partes'], ['processo', 'Número do processo'], ['data', 'Data']],
      principais: ['especie', 'partes', 'data']
    },
    outro: {
      nome: 'Outro documento',
      campos: [['descricao', 'O que é'], ['pessoa', 'De quem ou sobre quem'], ['detalhe', 'Detalhe'], ['data', 'Data ou ano']],
      principais: ['descricao']
    }
  };

  const MODELOS = { enxuto: 'Enxuto', medio: 'Médio', completo: 'Completo' };

  /* Remove ou troca tudo o que o OneDrive e o Windows recusam: " * : < > ? / \ |  */
  function limpar(valor) {
    let s = String(valor == null ? '' : valor).normalize('NFC');
    s = s.replace(/[\u00a0\u202f\u2007\t\r\n]+/g, ' ');
    s = s.replace(/[\u0000-\u001f\u007f\u00ad\u200b-\u200f\u2028\u2029\u2060\ufeff]/g, '');
    let abre = true;
    s = s.replace(/"/g, () => { const a = abre ? '\u201c' : '\u201d'; abre = !abre; return a; });
    s = s.replace(/\s*:\s+/g, ' - ').replace(/\s+:/g, ' -').replace(/:/g, '-');
    s = s.replace(/\s+[\/\\|]+\s+/g, ' - ').replace(/\s*[\/\\|]+\s*/g, '-');
    s = s.replace(/[*?<>]/g, '');
    s = s.replace(/\s+/g, ' ').trim();
    return s.replace(/[\s.,;]+$/, '').replace(/^[\s.,;]+/, '');
  }

  const semAcento = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const maiusc = s => s.toLocaleUpperCase('pt-BR');

  /* "Maria Celina Bodin de Moraes" -> "BODIN DE MORAES, Maria Celina" (se o composto estiver na lista)
     "João da Silva Filho" -> "SILVA FILHO, João da" ; "BRASIL" -> "BRASIL" */
  function autor(bruto, compostos) {
    const nome = limpar(bruto);
    if (!nome) return '';
    if (nome.includes(',')) {
      const i = nome.indexOf(',');
      const pren = nome.slice(i + 1).trim();
      return maiusc(nome.slice(0, i).trim()) + (pren ? ', ' + pren : '');
    }
    const p = nome.split(' ');
    if (p.length === 1 || nome === maiusc(nome)) return maiusc(nome);
    for (const c of compostos || []) {
      const alvo = semAcento(c.trim());
      if (alvo && semAcento(nome).endsWith(' ' + alvo)) {
        const n = c.trim().split(/\s+/).length;
        return maiusc(p.slice(-n).join(' ')) + ', ' + p.slice(0, -n).join(' ');
      }
    }
    let corte = 1;
    if (p.length >= 3 && SUFIXOS.test(p[p.length - 1]) && !PARTICULAS.test(p[p.length - 2])) corte = 2;
    return maiusc(p.slice(-corte).join(' ')) + ', ' + p.slice(0, -corte).join(' ');
  }

  function autores(texto, op) {
    const o = Object.assign({}, PADRAO, op);
    const lista = String(texto || '').split(/;|\n/).map(a => autor(a, o.compostos)).filter(Boolean);
    if (lista.length > o.maxAutores) return lista[0] + ' et al.';
    return lista.join('; ');
  }

  const cheio = lista => lista.filter(Boolean);
  const virg = (...l) => cheio(l).join(', ');
  /* Junta com ponto, sem duplicar o ponto de abreviaturas como "et al." e "(org.)" */
  const ponto = (...l) => cheio(l).reduce((a, b) => a + (/\.$/.test(a) ? ' ' : '. ') + b);
  const seq = (...l) => (cheio(l).length ? ponto(...l) : '');

  function ano(texto) {
    const m = String(texto || '').match(/(?<!\d)(1[4-9]\d\d|20\d\d)(?!\d)/g);
    return m ? m[m.length - 1] : '';
  }
  /* Ano incerto, como a NBR 6023 prevê: [ca. 1995], [199-]. O "?" de [1995?] é proibido em nome de arquivo e vira "ca.". */
  const anoCampo = t => { const m = String(t || '').match(/^\s*\[?\s*(\d{4})\s*\?\s*\]?\s*$/); return m ? '[ca. ' + m[1] + ']' : limpar(t); };
  const paginas = t => { const s = limpar(String(t || '').replace(/\s*[\u2010-\u2015]\s*/g, '-').replace(/(\d)\s*-\s*(\d)/g, '$1-$2')); return s ? (/^p\./i.test(s) ? s : 'p. ' + s) : ''; };
  const edicao = t => { const s = limpar(t); return /^\d+[.ªa]?$/.test(s) ? parseInt(s, 10) + '. ed.' : (s && /ed$/.test(s) ? s + '.' : s); };
  const rotulo = (r, t) => { const s = limpar(t); return s ? (new RegExp('^' + r.replace('.', '\\.'), 'i').test(s) ? s : r + ' ' + s) : ''; };

  function corpo(tipo, modelo, f, op) {
    const o = Object.assign({}, PADRAO, op);
    const v = k => (k === 'ano' ? anoCampo(f.ano) : limpar(f[k]));
    const med = modelo !== 'enxuto', com = modelo === 'completo';
    const A = autores(f.autores, o);
    const T = cheio([v('titulo'), med && v('subtitulo')]).join(' - ');
    switch (tipo) {
      case 'livro':
        return virg(seq(A, T, com && edicao(f.edicao), med && v('cidade'), com && v('editora')), v('ano'));
      case 'capitulo': {
        const orgs = autores(f.orgs, o);
        const L = cheio([v('livro'), com && v('livroSubtitulo')]).join(' - ');
        const dentro = orgs ? seq('In ' + orgs + (med ? ' (org.)' : ''), L) : L && 'In ' + L;
        return virg(seq(A, T, dentro, com && edicao(f.edicao), med && v('cidade'), com && v('editora')), v('ano'), med && paginas(f.paginas));
      }
      case 'artigo': {
        if (!med) return virg(seq(A, T), v('ano'));
        const quando = com && v('periodo') ? (String(limpar(f.periodo + '#')).replace(/#$/, '') + ' ' + v('ano')).trim() : v('ano');
        return seq(A, T, virg(v('revista'), com && v('cidade'), rotulo('v.', f.volume), rotulo('n.', f.numero), paginas(f.paginas), quando));
      }
      case 'tese': {
        if (!med) return virg(seq(A, T), v('ano'));
        const g = { 'Tese': 'Doutorado', 'Dissertação': 'Mestrado', 'TCC': 'Graduação' }[v('trabalho')] || '';
        const t = v('trabalho') && v('trabalho') + (g ? ' (' + g + (com && v('programa') ? ' em ' + v('programa') : '') + ')' : '');
        const casa = virg(com && v('faculdade'), v('instituicao'), com && v('cidade'), v('ano'));
        return seq(A, T, com && t && casa ? t + ' - ' + casa : virg(t, casa));
      }
      case 'legislacao':
        if (!med) return virg(seq(maiusc(v('jurisdicao')), v('norma')), ano(f.data));
        return seq(maiusc(v('jurisdicao')), virg(v('norma'), v('data') && (v('norma') ? 'de ' : '') + v('data').replace(/^de /, '')), v('apelido'), com && v('publicacao'));
      case 'jurisprudencia': {
        if (!med) return virg(seq(v('tribunal'), v('caso')), ano(f.data));
        const turma = com && v('orgao'), trib = v('tribunal') && turma ? v('tribunal') + ' (' + turma + ')' : v('tribunal') || turma;
        return seq(maiusc(v('jurisdicao')), trib, v('caso'), com && v('tema'),
          virg(v('relator') && (/^rel\./i.test(v('relator')) ? '' : 'Rel. ') + v('relator'), (com && v('data') ? 'j. ' : '') + v('data')));
      }
      case 'peca':
        if (!med) return virg(seq(v('especie'), v('partes')), ano(f.data));
        return seq(v('especie'), v('partes'), com && v('processo') && 'Processo ' + v('processo'), v('data'));
      case 'outro':
        if (!med) return virg(seq(v('descricao'), v('pessoa')), ano(f.data) || v('data'));
        return seq(v('descricao'), v('pessoa'), v('detalhe'), v('data'));
      default: return '';
    }
  }

  /* Última barreira: vale para o nome pronto, venha de onde vier. */
  function proteger(nome) {
    let s = nome.replace(/["*:<>?\/\\|\u0000-\u001f]/g, '').replace(/_vti_/gi, 'vti').replace(/^~\$+/, '');
    s = s.replace(/\s+/g, ' ').replace(/^[\s.]+|[\s.]+$/g, '');
    return RESERVADOS.test(s) ? '_' + s : s;
  }

  const bytes = s => new TextEncoder().encode(s).length;

  /* Parte do caminho que vai para a nuvem: só o que vem depois da pasta do OneDrive. */
  function relativo(pasta) {
    const p = String(pasta || '').replace(/\\/g, '/').replace(/\/+$/, '');
    const m = p.match(/(?:^|\/)OneDrive[^/]*(?:\/(.*))?$/i);
    return m ? (m[1] || '') : p.replace(/^\/+/, '');
  }

  function medir(nome, pasta, op) {
    const o = Object.assign({}, PADRAO, op);
    const rel = relativo(pasta);
    const cauda = (rel ? rel.length + 1 : 0) + nome.length;
    const r = { nome: nome.length, bytes: bytes(nome), nuvem: o.reservaNuvem + cauda, windows: o.reservaWindows + cauda };
    r.cabe = r.nome <= o.limiteNome && r.bytes <= 255 && r.nuvem <= o.limiteNuvem && r.windows <= o.limiteWindows;
    return r;
  }

  function encurtarTitulo(t, tirar) {
    const s = limpar(t), alvo = Math.max(12, s.length - tirar - 1);
    if (s.length <= alvo) return s;
    const c = s.slice(0, alvo), i = c.lastIndexOf(' ');
    return (i > 8 ? c.slice(0, i) : c).replace(/[\s,;.-]+$/, '') + '\u2026';
  }

  /* Monta o nome e, se não couber, corta na ordem do menos para o mais importante. Nada é cortado em silêncio. */
  function nomear(tipo, modelo, ficha, op, pasta) {
    const o = Object.assign({}, PADRAO, op);
    const f = Object.assign({}, ficha), cortes = [];
    let oo = o;
    const faz = () => proteger(corpo(tipo, modelo, f, oo)) + o.extensao;
    let nome = faz(), m = medir(nome, pasta, o);
    const passos = [['livroSubtitulo', 'subtítulo do livro'], ['publicacao', 'publicação'], ['subtitulo', 'subtítulo'],
      ['faculdade', 'faculdade'], ['editora', 'editora'], ['tema', 'tema'], ['programa', 'curso']];
    for (const [k, r] of passos) {
      if (m.cabe) break;
      if (!limpar(f[k])) continue;
      const antes = nome; f[k] = ''; nome = faz();
      if (nome !== antes) { cortes.push(r); m = medir(nome, pasta, o); }
    }
    if (!m.cabe && /;/.test((f.autores || '') + (f.orgs || ''))) {
      const antes = nome; oo = Object.assign({}, o, { maxAutores: 1 }); nome = faz();
      if (nome !== antes) { cortes.push('coautores (et al.)'); m = medir(nome, pasta, o); }
    }
    for (const k of ['livro', 'titulo', 'apelido', 'partes', 'detalhe', 'descricao']) {
      if (m.cabe) break;
      if (!limpar(f[k])) continue;
      const falta = Math.max(m.nome - o.limiteNome, m.nuvem - o.limiteNuvem, m.windows - o.limiteWindows, m.bytes - 255);
      const novo = encurtarTitulo(f[k], falta);
      if (novo !== limpar(f[k])) { f[k] = novo; nome = faz(); cortes.push('fim do campo ' + campoNome(tipo, k)); m = medir(nome, pasta, o); }
    }
    const faltam = TIPOS[tipo].principais.filter(k => !limpar(ficha[k])).map(k => campoNome(tipo, k));
    return { nome, medida: m, cortes, faltam, pronto: m.cabe && nome !== o.extensao };
  }
  const campoNome = (tipo, k) => { const c = TIPOS[tipo].campos.find(x => x[0] === k); return c ? c[1].toLowerCase() : k; };

  /* Dois arquivos nunca recebem o mesmo nome. A comparação ignora maiúsculas, como fazem o macOS e o Windows. */
  function semConflito(nome, existentes) {
    const chave = s => s.normalize('NFC').toLocaleLowerCase('pt-BR');
    const usados = new Set([...existentes].map(chave));
    if (!usados.has(chave(nome))) return nome;
    const i = nome.lastIndexOf('.'), base = nome.slice(0, i), ext = nome.slice(i);
    for (let n = 2; ; n++) { const t = `${base} (${n})${ext}`; if (!usados.has(chave(t))) return t; }
  }

  function fraseCase(t) {
    const s = String(t || '').toLocaleLowerCase('pt-BR');
    return s.replace(/\p{L}/u, c => maiusc(c));
  }

  /* Sugestões por regra fixa, a partir do nome atual e dos metadados. O texto do PDF não é lido. */
  function sugerir(arquivo, meta) {
    const out = [], poe = (campo, valor, origem) => { const v = String(valor || '').trim(); if (v && !out.some(s => s.campo === campo && s.valor === v)) out.push({ campo, valor: v, origem }); };
    const lixo = /^(microsoft word|untitled|sem t[ií]tulo|documento\d*|scan|digitaliza|admin|user|usu[aá]rio|adobe|acrobat)|\.(docx?|indd|qxd|pdf|rtf)$/i;
    const m = meta || {};
    if (m.titulo && !lixo.test(m.titulo.trim())) poe('titulo', / /.test(m.titulo) && m.titulo === maiusc(m.titulo) ? fraseCase(m.titulo) : m.titulo, 'metadados');
    if (m.autor && !lixo.test(m.autor.trim())) poe('autores', m.autor, 'metadados');
    const base = String(arquivo || '').replace(/\.[a-z0-9]{2,4}$/i, '').replace(/_/g, ' ').replace(/(\s*\((\d+|OCR|compactado)\))+\s*$/i, '').trim();
    const r = base.match(/^((?:\p{Lu}[\p{Lu}'’ -]+, [^.;]+(?:; )?)+?)\. (.+)$/u);
    if (r) {
      poe('autores', r[1], 'nome do arquivo');
      const a = ano(r[2]);
      poe('titulo', a ? r[2].replace(new RegExp('[,. (]*' + a + '\\)?.*$'), '') : r[2], 'nome do arquivo');
    }
    poe('ano', ano(base), 'nome do arquivo');
    return out;
  }

  const api = { PADRAO, TIPOS, MODELOS, limpar, autor, autores, ano, corpo, proteger, medir, relativo, nomear, semConflito, fraseCase, sugerir };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  raiz.ABNT = api;
})(typeof globalThis !== 'undefined' ? globalThis : this);
