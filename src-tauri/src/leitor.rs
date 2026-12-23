//! O leitor de texto: Tesseract, rodando só neste computador. Recebe a imagem de uma página e devolve palavras com posição.

use crate::equipe::Equipe;
use crate::erro::{erro, Resultado};
use crate::fusao::{fundir, fundir_leitores, mesma_altura, separar, so_um, versalete, SEGURA};
use std::ffi::{c_char, c_float, c_int, c_uchar, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

type Ptr = *mut c_void;

// Assinaturas de tesseract/capi.h 5.5.6 e leptonica/allheaders.h 1.87.0, as versões fixadas em scripts/tesseract.mjs.
extern "C" {
    fn TessVersion() -> *const c_char;
    fn TessBaseAPICreate() -> Ptr;
    fn TessBaseAPIDelete(a: Ptr);
    fn TessBaseAPIInit2(
        a: Ptr,
        pasta: *const c_char,
        idiomas: *const c_char,
        motor: c_int,
    ) -> c_int;
    fn TessBaseAPISetVariable(a: Ptr, nome: *const c_char, valor: *const c_char) -> c_int;
    fn TessBaseAPISetPageSegMode(a: Ptr, modo: c_int);
    fn TessBaseAPISetImage(a: Ptr, d: *const c_uchar, w: c_int, h: c_int, bpp: c_int, bpl: c_int);
    fn TessBaseAPISetSourceResolution(a: Ptr, dpi: c_int);
    fn TessBaseAPIGetThresholdedImage(a: Ptr) -> Ptr;
    fn TessBaseAPIRecognize(a: Ptr, monitor: Ptr) -> c_int;
    fn TessBaseAPIMeanTextConf(a: Ptr) -> c_int;
    fn TessBaseAPIGetIterator(a: Ptr) -> Ptr;
    fn TessBaseAPIClear(a: Ptr);
    fn TessResultIteratorDelete(i: Ptr);
    fn TessResultIteratorGetPageIterator(i: Ptr) -> Ptr;
    fn TessResultIteratorNext(i: Ptr, nivel: c_int) -> c_int;
    fn TessResultIteratorGetUTF8Text(i: Ptr, nivel: c_int) -> *mut c_char;
    fn TessResultIteratorConfidence(i: Ptr, nivel: c_int) -> c_float;
    fn TessPageIteratorIsAtBeginningOf(i: Ptr, nivel: c_int) -> c_int;
    fn TessPageIteratorIsAtFinalElement(i: Ptr, nivel: c_int, item: c_int) -> c_int;
    fn TessPageIteratorBoundingBox(
        i: Ptr,
        nivel: c_int,
        e: *mut c_int,
        t: *mut c_int,
        d: *mut c_int,
        b: *mut c_int,
    ) -> c_int;
    fn TessPageIteratorBaseline(
        i: Ptr,
        nivel: c_int,
        x1: *mut c_int,
        y1: *mut c_int,
        x2: *mut c_int,
        y2: *mut c_int,
    ) -> c_int;
    fn TessDeleteText(t: *const c_char);
    fn TessMonitorCreate() -> Ptr;
    fn TessMonitorDelete(m: Ptr);
    fn TessMonitorSetCancelFunc(m: Ptr, f: unsafe extern "C" fn(Ptr, c_int) -> bool);
    fn TessMonitorSetCancelThis(m: Ptr, quem: Ptr);
    fn pixFindSkew(p: Ptr, angulo: *mut c_float, confianca: *mut c_float) -> c_int;
    fn pixDestroy(p: *mut Ptr);
    fn setMsgSeverity(nivel: c_int) -> c_int;
}
const LINHA: c_int = 2;
const PALAVRA: c_int = 3;
/// Página comum, com colunas e parágrafos.
const AUTOMATICO: c_int = 3;
/// Texto espalhado, em qualquer ponto da página.
const ESPALHADO: c_int = 11;
/// Um limiar só para a página toda, ou um para cada vizinhança, que resiste a fundo estampado e sombra.
const OTSU: &CStr = c"0";
const SAUVOLA: &CStr = c"2";
/// Linha com todas as palavras a partir daqui não precisa de segunda opinião.
const CERTA: f32 = 93.0;
/// Menos letras seguras do que isto numa página não dizem nada.
const POUCAS: usize = 20;
/// Letras de meia página de livro, mais ou menos.
const POUCO_TEXTO: usize = 900;

/// Dez idiomas, na ordem em que aparecem na tela.
pub const IDIOMAS: [&str; 10] = [
    "por", "fra", "eng", "spa", "ita", "lat", "deu", "frm", "grc", "ell",
];

/// A versão do Tesseract que veio no app.
pub fn versao() -> String {
    // SEGURANÇA: texto fixo, que vive enquanto o app estiver aberto.
    let v = unsafe { CStr::from_ptr(TessVersion()) };
    v.to_string_lossy().into_owned()
}

/// Página em tons de cinza, um byte por ponto, sem sobra no fim da linha.
#[derive(Clone)]
pub struct Figura {
    pub w: usize,
    pub h: usize,
    pub dpi: u32,
    pub cinza: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Palavra {
    pub texto: String,
    pub fim_da_linha: bool,
    /// Início e fim da linha de base, em pontos da figura, na direção da leitura.
    pub de: [f32; 2],
    pub ate: [f32; 2],
    pub alto: f32,
    /// De 0 a 100, segundo o próprio leitor.
    pub certeza: f32,
}

#[derive(Default, Debug)]
pub struct Leitura {
    pub palavras: Vec<Palavra>,
    pub confianca: i32,
    /// Quanto girar a página no sentido do relógio, em graus, para as linhas ficarem retas. Já aplicado às palavras.
    pub angulo: f32,
    /// Quartos de volta no sentido do relógio para a página ficar em pé. Não aplicado às palavras.
    pub quartos: u8,
}

/// A mesma página, do mesmo tamanho, vista por outras cores.
pub struct Cores {
    pub vermelho: Vec<u8>,
    /// O mais claro dos três canais em cada ponto.
    pub claro: Vec<u8>,
}

impl Leitura {
    /// Letras em palavras lidas com segurança.
    fn seguras(&self) -> usize {
        let boas = self.palavras.iter().filter(|p| p.certeza >= 70.0);
        boas.map(|p| p.texto.chars().count()).sum()
    }

    /// A maior parte do texto corre de cima para baixo ou de baixo para cima. O leitor às vezes lê assim, sem avisar.
    fn de_lado(&self) -> bool {
        let (mut em_pe, mut de_lado) = (0.0, 0.0);
        for p in &self.palavras {
            let (x, y) = ((p.ate[0] - p.de[0]).abs(), (p.ate[1] - p.de[1]).abs());
            *(if y > x { &mut de_lado } else { &mut em_pe }) += x.max(y);
        }
        de_lado > em_pe
    }

    /// Quartos de volta no sentido do relógio que faltam para a maior parte do texto correr da esquerda para a direita.
    fn sentido(&self) -> u8 {
        let mut s = [0.0f32; 4];
        for p in &self.palavras {
            let (x, y) = (p.ate[0] - p.de[0], p.ate[1] - p.de[1]);
            let q = match (x.abs() >= y.abs(), x >= 0.0, y >= 0.0) {
                (true, true, _) => 0,
                (true, false, _) => 2,
                (false, _, true) => 3,
                (false, _, false) => 1,
            };
            s[q] += x.hypot(y);
        }
        (0..4u8).fold(0, |m, q| if s[q as usize] > s[m as usize] { q } else { m })
    }

    fn letras(&self) -> usize {
        self.palavras.iter().map(|p| p.texto.chars().count()).sum()
    }

    /// Devolve as palavras à posição em que a página veio.
    fn desvirar(&mut self, f: &Figura) {
        for p in &mut self.palavras {
            p.de = desvira(p.de, self.quartos, f.w as f32, f.h as f32);
            p.ate = desvira(p.ate, self.quartos, f.w as f32, f.h as f32);
        }
    }

    /// Parte grande da página foi lida sem segurança.
    fn dificil(&self) -> bool {
        self.palavras.len() >= 4 && self.seguras() * 4 < self.letras() * 3
    }

    /// Página boa, mas com uma linha que quase não se leu: título em versalete, letra enfeitada, trecho à mão.
    fn linha_duvidosa(&self) -> bool {
        self.palavras
            .split_inclusive(|p| p.fim_da_linha)
            .any(duvidosa)
    }

    /// O relance, que costuma ver menos, viu bem mais do que esta leitura.
    fn falta_texto(&self, relance: usize) -> bool {
        relance > POUCAS && relance * 3 > self.seguras() * 4
    }
}

/// Metade das letras da linha, ou mais, foi lida sem segurança.
pub fn duvidosa(linha: &[Palavra]) -> bool {
    let letras = |p: &Palavra| p.texto.chars().filter(|c| c.is_alphanumeric()).count();
    let todas: usize = linha.iter().map(letras).sum();
    let ruins = linha
        .iter()
        .filter(|p| p.certeza < 70.0 || (p.certeza < SEGURA && versalete(&p.texto)));
    todas >= 6 && ruins.map(letras).sum::<usize>() * 2 >= todas
}

impl Figura {
    /// Gira em torno do centro, no sentido do relógio, sem mudar o tamanho. O que entra pela borda é branco.
    fn girada(&self, graus: f32) -> Figura {
        let (s, c) = graus.to_radians().sin_cos();
        let (cx, cy) = ((self.w as f32 - 1.0) / 2.0, (self.h as f32 - 1.0) / 2.0);
        let mut cinza = vec![255u8; self.w * self.h];
        for (y, linha) in cinza.chunks_mut(self.w).enumerate() {
            let dy = y as f32 - cy;
            for (x, p) in linha.iter_mut().enumerate() {
                let dx = x as f32 - cx;
                let (ox, oy) = (cx + dx * c + dy * s, cy - dx * s + dy * c);
                if ox < 0.0 || oy < 0.0 || ox >= (self.w - 1) as f32 || oy >= (self.h - 1) as f32 {
                    continue;
                }
                let (ix, iy) = (ox as usize, oy as usize);
                let (fx, fy) = (ox - ix as f32, oy - iy as f32);
                let v = |a: usize, b: usize| self.cinza[(iy + b) * self.w + ix + a] as f32;
                let alto = v(0, 0) * (1.0 - fx) + v(1, 0) * fx;
                let baixo = v(0, 1) * (1.0 - fx) + v(1, 1) * fx;
                *p = (alto * (1.0 - fy) + baixo * fy + 0.5) as u8;
            }
        }
        Figura { cinza, ..*self }
    }

    /// Pinta de branco o lugar de uma linha já lida.
    fn apagar(&mut self, linha: &[Palavra]) {
        for p in linha {
            let (e, d) = (p.de[0].min(p.ate[0]), p.de[0].max(p.ate[0]));
            let (topo, base) = (p.de[1].min(p.ate[1]), p.de[1].max(p.ate[1]));
            // Até o alto dos acentos e o pé do "p", com uma folga para os lados que alcança a palavra seguinte.
            let faixa = |de: f32, ate: f32, fim: usize| {
                (de.max(0.0) as usize).min(fim)..(ate.max(0.0) as usize).min(fim)
            };
            let colunas = faixa(e - 0.4 * p.alto, d + 0.4 * p.alto, self.w);
            for y in faixa(topo - 1.1 * p.alto, base + 0.3 * p.alto, self.h) {
                self.cinza[y * self.w..][colunas.clone()].fill(255);
            }
        }
    }

    /// Quartos de volta no sentido do relógio.
    fn virada(&self, quartos: u8) -> Figura {
        let (w, h) = if quartos % 2 == 1 {
            (self.h, self.w)
        } else {
            (self.w, self.h)
        };
        let mut cinza = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let (ox, oy) = match quartos % 4 {
                    1 => (y, self.h - 1 - x),
                    2 => (self.w - 1 - x, self.h - 1 - y),
                    3 => (self.w - 1 - y, x),
                    _ => (x, y),
                };
                cinza[y * w + x] = self.cinza[oy * self.w + ox];
            }
        }
        Figura {
            w,
            h,
            cinza,
            dpi: self.dpi,
        }
    }

    /// Metade do tamanho, para um teste rápido.
    fn metade(&self) -> Figura {
        let (w, h) = (self.w / 2, self.h / 2);
        let mut cinza = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let i = 2 * y * self.w + 2 * x;
                let s = [i, i + 1, i + self.w, i + self.w + 1]
                    .iter()
                    .map(|&j| self.cinza[j] as u32)
                    .sum::<u32>();
                cinza.push((s / 4) as u8);
            }
        }
        Figura {
            w,
            h,
            dpi: self.dpi / 2,
            cinza,
        }
    }
}

/// Desfaz os quartos de volta num ponto: da figura virada para a original, de tamanho `w` x `h`.
fn desvira([x, y]: [f32; 2], quartos: u8, w: f32, h: f32) -> [f32; 2] {
    match quartos % 4 {
        1 => [y, h - x],
        2 => [w - x, h - y],
        3 => [w - y, x],
        _ => [x, y],
    }
}

/// Troca sinais que parecem letras, mas que a busca dos leitores de PDF não acha: o "mi" que é símbolo de medida, no
/// meio de palavra grega, as ligaduras "ﬁ" e "ﬂ" e o sinal de grau em "n°".
pub fn para_procurar(t: &str) -> String {
    let grega = t
        .chars()
        .any(|c| matches!(c, 'α'..='ω' | 'ά'..='ώ' | '\u{1F00}'..='\u{1FFF}'));
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        match c {
            'µ' if grega => s.push('μ'),
            'ﬀ' => s.push_str("ff"),
            'ﬁ' => s.push_str("fi"),
            'ﬂ' => s.push_str("fl"),
            'ﬃ' => s.push_str("ffi"),
            'ﬄ' => s.push_str("ffl"),
            // "n°" com sinal de grau: em português é sempre número.
            '°' if matches!(s.as_str(), "n" | "N") => s.push('º'),
            c => s.push(c),
        }
    }
    s
}

/// Uma pasta que vem com o app: dentro do pacote ou, no desenvolvimento, na pasta do projeto.
pub fn pasta_do_pacote(nome: &str, _no_projeto: &str) -> PathBuf {
    let app = std::env::current_exe()
        .ok()
        .and_then(|e| e.canonicalize().ok())
        .and_then(|e| e.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let no_pacote = if cfg!(target_os = "macos") {
        app.join("../Resources").join(nome)
    } else {
        app.join(nome)
    };
    #[cfg(debug_assertions)]
    if !no_pacote.exists() {
        return Path::new(env!("CARGO_MANIFEST_DIR")).join(_no_projeto);
    }
    no_pacote
}

unsafe extern "C" fn parou(quem: Ptr, _: c_int) -> bool {
    // SEGURANÇA: `quem` é o aviso de parada, emprestado durante toda a leitura.
    unsafe { &*(quem as *const AtomicBool) }.load(Ordering::Relaxed)
}

/// Um leitor por linha de trabalho. Cada um tem a própria memória.
pub struct Leitor(Ptr);

// SEGURANÇA: o leitor não guarda nada ligado à linha de trabalho que o criou, e só uma o usa por vez.
unsafe impl Send for Leitor {}

impl Leitor {
    pub fn novo(idiomas: &[String]) -> Resultado<Self> {
        if idiomas.is_empty() || idiomas.iter().any(|i| !IDIOMAS.contains(&i.as_str())) {
            return erro("idioma", "Escolha ao menos um idioma.");
        }
        let pasta = pasta_do_pacote("idiomas", "tesseract/idiomas");
        // O prefixo \\?\ do Windows não é aceito pelas funções comuns de arquivo.
        let texto = pasta.to_string_lossy();
        let texto = texto.strip_prefix(r"\\?\").unwrap_or(&texto);
        let falta = || {
            eprintln!("Tesseract não abriu os idiomas em {}", pasta.display());
            erro(
                "leitor",
                "O app está incompleto: faltam os idiomas do OCR. Instale-o de novo.",
            )
        };
        let (Ok(onde), Ok(quais)) = (CString::new(texto), CString::new(idiomas.join("+"))) else {
            return falta();
        };
        // SEGURANÇA: ponteiros válidos durante as chamadas; `Drop` libera o leitor.
        unsafe {
            setMsgSeverity(6); // nenhum aviso da Leptonica no terminal
            let l = Leitor(TessBaseAPICreate());
            let nada = if cfg!(windows) { c"nul" } else { c"/dev/null" };
            TessBaseAPISetVariable(l.0, c"debug_file".as_ptr(), nada.as_ptr());
            // 1 = só a rede LSTM, a única dos modelos rápidos.
            if TessBaseAPIInit2(l.0, onde.as_ptr(), quais.as_ptr(), 1) != 0 {
                return falta();
            }
            TessBaseAPISetVariable(l.0, c"debug_file".as_ptr(), nada.as_ptr());
            TessBaseAPISetPageSegMode(l.0, AUTOMATICO);
            Ok(l)
        }
    }

    /// Lê a página. Com `endireitar`, mede a inclinação e devolve as palavras já na página reta.
    /// Se a primeira leitura não convencer, procura a posição em que a página fica em pé e, se preciso, insiste com a
    /// lupa ou com outros preparos da imagem. `cores` desenha a página de novo, e só é chamada nesse último caso.
    pub fn ler(
        &mut self,
        f: &Figura,
        endireitar: bool,
        parar: &AtomicBool,
        cores: &dyn Fn() -> Resultado<Cores>,
        equipe: &Equipe,
    ) -> Resultado<Leitura> {
        let mut l = if equipe.sozinho {
            self.ler_com(f, endireitar, parar, equipe)?
        } else {
            self.ler_juntos(f, endireitar, parar, cores, equipe)?
        };
        separar(&mut l.palavras);
        Ok(l)
    }

    fn ler_juntos(
        &mut self,
        f: &Figura,
        endireitar: bool,
        parar: &AtomicBool,
        cores: &dyn Fn() -> Resultado<Cores>,
        equipe: &Equipe,
    ) -> Resultado<Leitura> {
        let mut l = self.tentar(f, endireitar, parar)?;
        let quase_nada = l.palavras.len() < 4;
        let menor = f.metade();
        if !(quase_nada || l.confianca < 65 || l.de_lado() || l.dificil()) {
            // Página com pouco texto: vale um relance para ver se não ficou letra para trás.
            if l.letras() > POUCO_TEXTO || !l.falta_texto(self.relance(&menor, parar)?) {
                if equipe.lupa.is_some() && l.linha_duvidosa() {
                    self.insistir(f, &mut l, true, parar, cores, equipe)?;
                }
                return Ok(l);
            }
        }
        let (quartos, seguras) = self.posicao(&menor, parar)?;
        if quase_nada && seguras < POUCAS {
            return Ok(l); // página em branco ou só com figura
        }
        if quartos != 0 {
            l = self.tentar(&f.virada(quartos), endireitar, parar)?;
            l.quartos = quartos;
        }
        if quase_nada || l.dificil() || l.falta_texto(seguras) {
            self.insistir(f, &mut l, false, parar, cores, equipe)?;
        }
        l.desvirar(f);
        Ok(l)
    }

    /// Lê com um leitor só, o que a pessoa escolheu. O Tesseract mede a inclinação e, quando a leitura sai mal, procura a
    /// posição em que a página fica em pé. Nenhuma palavra vem dele.
    fn ler_com(
        &mut self,
        f: &Figura,
        endireitar: bool,
        parar: &AtomicBool,
        equipe: &Equipe,
    ) -> Resultado<Leitura> {
        let mut l = self.uma_leitura(f, endireitar, parar, equipe)?;
        let mut quartos = l.sentido();
        if quartos == 0 && (l.palavras.len() < 4 || l.confianca < 65 || l.dificil()) {
            quartos = self.posicao(&f.metade(), parar)?.0;
        }
        if quartos != 0 {
            let virada = self.uma_leitura(&f.virada(quartos), endireitar, parar, equipe)?;
            // Na dúvida, a página fica como está.
            if virada.sentido() == 0 && virada.seguras() >= l.seguras() {
                l = virada;
                l.quartos = quartos;
            }
        }
        l.palavras = so_um(std::mem::take(&mut l.palavras));
        l.desvirar(f);
        Ok(l)
    }

    fn uma_leitura(
        &mut self,
        f: &Figura,
        endireitar: bool,
        parar: &AtomicBool,
        equipe: &Equipe,
    ) -> Resultado<Leitura> {
        let mut angulo = 0.0;
        if endireitar {
            self.mostrar(f);
            angulo = self.inclinacao();
            // SEGURANÇA: só esvazia a memória do leitor.
            unsafe { TessBaseAPIClear(self.0) };
        }
        let reta = (angulo != 0.0).then(|| f.girada(angulo));
        let f = reta.as_ref().unwrap_or(f);
        let palavras = match (&equipe.lupa, &equipe.visao) {
            (Some(lupa), _) => lupa.ler(f, parar)?,
            (_, Some(visao)) => match visao.ler(f, parar) {
                Some(p) => p,
                None if parar.load(Ordering::Relaxed) => return erro("cancelado", "Cancelado."),
                None => {
                    return erro(
                        "leitor",
                        "O leitor do Mac não conseguiu ler. Escolha Auto e tente de novo.",
                    )
                }
            },
            _ => vec![],
        };
        let soma: f32 = palavras.iter().map(|p| p.certeza).sum();
        Ok(Leitura {
            confianca: (soma / palavras.len().max(1) as f32) as i32,
            palavras,
            angulo,
            quartos: 0,
        })
    }

    /// Quantos quartos de volta faltam para a página ficar em pé, e quantas letras seguras se leem assim.
    /// Procurando texto espalhado, o leitor só reconhece linhas em pé, e a posição certa se destaca das outras.
    fn posicao(&mut self, menor: &Figura, parar: &AtomicBool) -> Resultado<(u8, usize)> {
        let (mut melhor, mut em_pe) = ((0, 0), 0);
        for q in [0, 2, 1, 3] {
            let n = self.relance(&menor.virada(q), parar)?;
            // Na dúvida, a página fica como está.
            if q == 0 || n > POUCAS.max(melhor.1 * if melhor.0 == 0 { 2 } else { 1 }) {
                melhor = (q, n);
            }
            // Muito texto numa posição e pouco na contrária: a página não está de lado.
            if q == 2 && melhor.1 > POUCAS * 10 && melhor.1 > 2 * em_pe.min(n) {
                break;
            }
            em_pe = n;
        }
        Ok(melhor)
    }

    /// Letras seguras que se veem numa leitura rápida, com a figura pela metade.
    fn relance(&mut self, menor: &Figura, parar: &AtomicBool) -> Resultado<usize> {
        Ok(self
            .com_preparo(ESPALHADO, SAUVOLA, menor, parar)?
            .seguras())
    }

    /// Lê de novo com a lupa e, no Mac, também com o leitor do sistema, ao mesmo tempo. Sem a lupa, faz mais três leituras, com outra cor e outro modo de separar letra e fundo.
    /// Em cada lugar da página fica a palavra lida com mais segurança. Se a página já era `boa`, o que foi bem lido
    /// não muda.
    fn insistir(
        &mut self,
        f: &Figura,
        l: &mut Leitura,
        boa: bool,
        parar: &AtomicBool,
        cores: &dyn Fn() -> Resultado<Cores>,
        equipe: &Equipe,
    ) -> Resultado<()> {
        let pronta = |cinza: Vec<u8>| {
            let f = Figura { cinza, ..*f }.virada(l.quartos);
            if l.angulo != 0.0 {
                f.girada(l.angulo)
            } else {
                f
            }
        };
        let mut vista = pronta(f.cinza.clone());
        if boa {
            // Os outros só precisam olhar o que ficou em dúvida ou para trás. Sem isto, um rabisco na margem faria a
            // página toda ser lida de novo.
            for linha in l.palavras.split_inclusive(|p| p.fim_da_linha) {
                if linha.iter().all(|p| p.certeza >= CERTA) {
                    vista.apagar(linha);
                }
            }
        }
        let mut passadas = vec![std::mem::take(&mut l.palavras)];
        if let Some(lupa) = &equipe.lupa {
            let (da_lupa, do_sistema) = std::thread::scope(|s| {
                let v = equipe.visao.as_ref();
                let v = v.map(|v| s.spawn(|| v.ler(&vista, parar)));
                let l = lupa.ler(&vista, parar);
                (l, v.and_then(|v| v.join().ok()).flatten())
            });
            passadas.push(da_lupa?);
            passadas.push(do_sistema.unwrap_or_default());
            l.palavras = fundir_leitores(passadas, boa);
        } else {
            let Cores { vermelho, claro } = cores()?;
            // Tinta colorida some no cinza, mas não no vermelho; fundo colorido clareia no canal mais claro.
            for (figura, modo) in [
                (vista, AUTOMATICO),
                (pronta(vermelho), ESPALHADO),
                (pronta(claro), ESPALHADO),
            ] {
                passadas.push(self.com_preparo(modo, SAUVOLA, &figura, parar)?.palavras);
            }
            l.palavras = fundir(passadas);
        }
        Ok(())
    }

    /// Uma leitura com outro modo e outro limiar. Depois tudo volta ao normal.
    fn com_preparo(
        &mut self,
        modo: c_int,
        limiar: &CStr,
        f: &Figura,
        parar: &AtomicBool,
    ) -> Resultado<Leitura> {
        let quem = self.0;
        let ajustar = |modo, limiar: &CStr| {
            // SEGURANÇA: só muda dois ajustes do leitor.
            unsafe {
                TessBaseAPISetPageSegMode(quem, modo);
                TessBaseAPISetVariable(quem, c"thresholding_method".as_ptr(), limiar.as_ptr());
            }
        };
        ajustar(modo, limiar);
        let r = self.tentar(f, false, parar);
        ajustar(AUTOMATICO, OTSU);
        r
    }

    fn tentar(&mut self, f: &Figura, endireitar: bool, parar: &AtomicBool) -> Resultado<Leitura> {
        let mut angulo = 0.0;
        self.mostrar(f);
        if endireitar {
            angulo = self.inclinacao();
            if angulo != 0.0 {
                self.mostrar(&f.girada(angulo));
            }
        }
        // SEGURANÇA: o monitor e o aviso de parada vivem até o fim da chamada.
        let feito = unsafe {
            let m = TessMonitorCreate();
            TessMonitorSetCancelFunc(m, parou);
            TessMonitorSetCancelThis(m, parar as *const AtomicBool as Ptr);
            let r = TessBaseAPIRecognize(self.0, m);
            TessMonitorDelete(m);
            r
        };
        if parar.load(Ordering::Relaxed) {
            return erro("cancelado", "Cancelado.");
        }
        let mut l = Leitura {
            angulo,
            ..Leitura::default()
        };
        if feito == 0 {
            // SEGURANÇA: só lê o resultado da chamada anterior.
            l.confianca = unsafe { TessBaseAPIMeanTextConf(self.0) };
            l.palavras = self.palavras();
        }
        unsafe { TessBaseAPIClear(self.0) };
        Ok(l)
    }

    fn mostrar(&mut self, f: &Figura) {
        // SEGURANÇA: o Tesseract copia a imagem, que tem exatamente w x h bytes.
        assert_eq!(f.cinza.len(), f.w * f.h);
        unsafe {
            TessBaseAPISetImage(
                self.0,
                f.cinza.as_ptr(),
                f.w as c_int,
                f.h as c_int,
                1,
                f.w as c_int,
            );
            TessBaseAPISetSourceResolution(self.0, f.dpi as c_int);
        }
    }

    /// Em graus, no sentido do relógio. Zero quando a página já está reta ou quando não há certeza.
    fn inclinacao(&mut self) -> f32 {
        let (mut angulo, mut certeza) = (0.0, 0.0);
        // SEGURANÇA: a imagem em preto e branco é nossa e é destruída logo depois.
        unsafe {
            let mut p = TessBaseAPIGetThresholdedImage(self.0);
            if p.is_null() {
                return 0.0;
            }
            let r = pixFindSkew(p, &mut angulo, &mut certeza);
            pixDestroy(&mut p);
            if r != 0 || certeza < 3.0 || !(0.2..=6.9).contains(&f32::abs(angulo)) {
                return 0.0;
            }
        }
        angulo
    }

    fn palavras(&mut self) -> Vec<Palavra> {
        let mut saida: Vec<Palavra> = vec![];
        // SEGURANÇA: o iterador é usado só aqui, antes de o leitor mudar, e liberado no fim.
        unsafe {
            let it = TessBaseAPIGetIterator(self.0);
            if it.is_null() {
                return saida;
            }
            let pi = TessResultIteratorGetPageIterator(it);
            let base = |nivel| {
                let mut n = [0; 4];
                let [a, b, c, d] = &mut n;
                TessPageIteratorBaseline(pi, nivel, a, b, c, d);
                n.map(|v| v as f32)
            };
            let mut linha = [0.0f32; 4];
            let mut primeira = 0;
            loop {
                if TessPageIteratorIsAtBeginningOf(pi, LINHA) != 0 {
                    linha = base(LINHA);
                    // Inclinação mínima vira linha reta: os leitores de PDF selecionam melhor assim.
                    let (dx, dy) = ((linha[2] - linha[0]).abs(), (linha[3] - linha[1]).abs());
                    if dy < dx * 0.004 {
                        let y = (linha[1] + linha[3]) / 2.0;
                        (linha[1], linha[3]) = (y, y);
                    }
                    primeira = saida.len();
                }
                let t = TessResultIteratorGetUTF8Text(it, PALAVRA);
                if !t.is_null() {
                    let texto = para_procurar(CStr::from_ptr(t).to_string_lossy().trim());
                    TessDeleteText(t);
                    let (mut e, mut c, mut d, mut b) = (0, 0, 0, 0);
                    TessPageIteratorBoundingBox(pi, PALAVRA, &mut e, &mut c, &mut d, &mut b);
                    let w = base(PALAVRA);
                    let tamanho = (w[2] - w[0]).hypot(w[3] - w[1]);
                    if !texto.is_empty() && tamanho >= 1.0 {
                        // Projeta a palavra na linha de base da linha inteira, para todas ficarem alinhadas.
                        let (lx, ly) = (linha[2] - linha[0], linha[3] - linha[1]);
                        let l2 = lx * lx + ly * ly;
                        let (de, dir) = if l2 > 0.0 {
                            let k = ((w[0] - linha[0]) * lx + (w[1] - linha[1]) * ly) / l2;
                            let l = l2.sqrt();
                            ([linha[0] + k * lx, linha[1] + k * ly], [lx / l, ly / l])
                        } else {
                            (
                                [w[0], w[1]],
                                [(w[2] - w[0]) / tamanho, (w[3] - w[1]) / tamanho],
                            )
                        };
                        // Altura da caixa, descontado o que se deve à inclinação.
                        let (lw, lh) = ((d - e) as f32, (b - c) as f32);
                        let alto = if dir[0].abs() >= dir[1].abs() {
                            lh - lw * dir[1].abs()
                        } else {
                            lw - lh * dir[0].abs()
                        };
                        saida.push(Palavra {
                            texto,
                            fim_da_linha: false,
                            de,
                            ate: [de[0] + dir[0] * tamanho, de[1] + dir[1] * tamanho],
                            alto: alto.max(4.0),
                            certeza: TessResultIteratorConfidence(it, PALAVRA),
                        });
                    }
                }
                if TessPageIteratorIsAtFinalElement(pi, LINHA, PALAVRA) != 0 {
                    let l = &mut saida[primeira..];
                    if !l.is_empty() {
                        mesma_altura(l);
                        l[l.len() - 1].fim_da_linha = true;
                    }
                }
                if TessResultIteratorNext(it, PALAVRA) == 0 {
                    break;
                }
            }
            TessResultIteratorDelete(it);
        }
        saida
    }
}

impl Drop for Leitor {
    fn drop(&mut self) {
        // SEGURANÇA: criado em `novo` e liberado uma só vez.
        unsafe { TessBaseAPIDelete(self.0) };
        self.0 = null_mut();
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sentido_do_texto() {
        let l = |x: f32, y: f32| Leitura {
            palavras: vec![Palavra {
                texto: "queijo".into(),
                fim_da_linha: true,
                de: [100.0, 100.0],
                ate: [100.0 + x, 100.0 + y],
                alto: 20.0,
                certeza: 90.0,
            }],
            ..Leitura::default()
        };
        // Em cada caso, virar esses quartos põe a palavra em pé: o começo dela fica à esquerda do fim.
        for (x, y) in [(80.0, 5.0), (3.0, -80.0), (-80.0, 4.0), (-2.0, 80.0)] {
            let l = l(x, y);
            let q = l.sentido();
            let p = &l.palavras[0];
            let (mut de, mut ate) = (p.de, p.ate);
            for _ in 0..q {
                // Um quarto de volta no sentido do relógio, numa página de 200 por 200.
                (de, ate) = ([200.0 - de[1], de[0]], [200.0 - ate[1], ate[0]]);
            }
            assert!(ate[0] - de[0] > 70.0, "{x} {y} {q}");
        }
        assert_eq!(Leitura::default().sentido(), 0);
    }

    #[test]
    fn letras_que_a_busca_acha() {
        assert_eq!(para_procurar("\u{b5}πορεί"), "\u{3bc}πορεί");
        assert_eq!(para_procurar("5\u{b5}m"), "5\u{b5}m", "medida fica");
        assert_eq!(para_procurar("ﬁm aﬂito oﬃcium"), "fim aflito officium");
    }
}
