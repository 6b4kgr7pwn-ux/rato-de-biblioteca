//! O que toda tarefa que cria uma cópia usa: marcas do original, espaço no disco, provisório e entrega ao lado dele.

use crate::erro::{erro, Resultado};
use crate::renomear::mover_sem_substituir;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// O que se descobre olhando os bytes do arquivo, sem abri-lo como PDF.
#[derive(Default)]
pub struct Marcas {
    /// Toda assinatura digital deixa um /ByteRange à vista no arquivo.
    pub assinado: bool,
    pub pdfa: bool,
    /// Tem objetos de segunda geração, que o PDFium confunde com os de primeira. São raros e antigos.
    pub geracoes: bool,
}

/// Lê aos poucos, sem carregar o arquivo inteiro na memória.
pub fn marcas(caminho: &Path) -> io::Result<Marcas> {
    const SOBRA: usize = 32;
    let mut f = File::open(caminho)?;
    let mut bloco = vec![0u8; 1 << 20];
    let (mut tem, mut m) = (0, Marcas::default());
    loop {
        let n = f.read(&mut bloco[tem..])?;
        if n == 0 {
            return Ok(m);
        }
        let b = &bloco[..tem + n];
        for (i, &c) in b.iter().enumerate() {
            match c {
                b'/' if b[i..].starts_with(b"/ByteRange") => m.assinado = true,
                b'p' if b[i..].starts_with(b"pdfaid") => m.pdfa = true,
                b'j' if b[..=i].ends_with(b" obj") => {
                    // "12 0 obj": o número do meio é a geração.
                    let antes = &b[..i - 3];
                    let g = antes
                        .iter()
                        .rev()
                        .take_while(|d| d.is_ascii_digit())
                        .count();
                    let (resto, geracao) = antes.split_at(antes.len() - g);
                    m.geracoes |= (1..=5).contains(&g)
                        && resto.len() >= 2
                        && resto[resto.len() - 1] == b' '
                        && resto[resto.len() - 2].is_ascii_digit()
                        && geracao.iter().any(|&d| d != b'0');
                }
                _ => {}
            }
        }
        // O fim do bloco volta para o começo, porque a marca pode estar partida entre os dois.
        let cheio = b.len();
        tem = cheio.min(SOBRA);
        bloco.copy_within(cheio - tem..cheio, 0);
    }
}

pub fn recusar_assinado<T>() -> Resultado<T> {
    erro(
        "assinado",
        "Este PDF tem assinatura digital. Qualquer alteração a invalidaria, então não mexi nele. Renomear continua possível.",
    )
}

/// "Livro (OCR).pdf" ou, se já existir, "Livro (OCR) (2).pdf". Devolve também se precisou cortar o nome.
/// `marca` é o que distingue a cópia, com o espaço antes: " (OCR)". Fica vazia quando o tipo do arquivo já basta.
fn nome_do_resultado(original: &Path, marca: &str, tipo: &str, vez: u32) -> (String, bool) {
    let nome = original.file_stem().unwrap_or_default().to_string_lossy();
    let mut base = nome.as_ref();
    // OCR de um arquivo que já é resultado de OCR não empilha sufixos.
    let partido = base.rsplit_once(marca);
    if let Some((antes, n)) = partido.filter(|_| !marca.is_empty()) {
        let numero = n.is_empty()
            || n.strip_prefix(" (")
                .and_then(|n| n.strip_suffix(')'))
                .is_some_and(|n| n.parse::<u32>().is_ok());
        if numero && !antes.is_empty() {
            base = antes;
        }
    }
    let fim = if vez < 2 {
        format!("{marca}.{tipo}")
    } else {
        format!("{marca} ({vez}).{tipo}")
    };
    let mut base = base.trim_end_matches(['.', ' ']).to_owned();
    let inteiro = base.len();
    while base.len() + fim.len() > 255 {
        base.pop();
    }
    let cortou = base.len() < inteiro;
    (
        format!("{}{fim}", base.trim_end_matches(['.', ' '])),
        cortou,
    )
}

/// Leva o resultado de Temporários para junto do original, sem nunca substituir nada.
pub fn entregar(
    pronto: &Path,
    original: &Path,
    marca: &str,
    tipo: &str,
) -> Resultado<(PathBuf, bool)> {
    let pasta = original.parent().unwrap_or(original);
    for vez in 1..1000 {
        let (nome, cortou) = nome_do_resultado(original, marca, tipo, vez);
        let destino = pasta.join(nome);
        let r = match mover_sem_substituir(pronto, &destino) {
            // Pendrive ou outro disco: não dá para só mover, é preciso copiar.
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices => copiar(pronto, &destino),
            r => r,
        };
        match r {
            Ok(()) => return Ok((destino, cortou)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    erro("existe", "Há cópias demais com esse nome na pasta.")
}

fn copiar(de: &Path, para: &Path) -> io::Result<()> {
    let mut origem = File::open(de)?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(para)?;
    let r = io::copy(&mut origem, &mut f).and_then(|_| f.sync_all());
    drop(f);
    if r.is_err() {
        let _ = fs::remove_file(para);
    }
    r
}

/// Quanto cabe ainda no disco dessa pasta. `None` se o sistema não souber dizer.
#[cfg(unix)]
fn espaco_livre(pasta: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(pasta.as_os_str().as_bytes()).ok()?;
    // SEGURANÇA: `s` é preenchido pela chamada e só é lido se ela der certo.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        #[allow(clippy::unnecessary_cast)]
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then_some(s.f_bavail as u64 * s.f_frsize as u64)
    }
}

#[cfg(windows)]
fn espaco_livre(pasta: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let w: Vec<u16> = pasta.as_os_str().encode_wide().chain([0]).collect();
    let mut livre = 0u64;
    // SEGURANÇA: a cadeia termina em zero, e os ponteiros que não interessam podem ser nulos.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            w.as_ptr(),
            &mut livre,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(livre)
}

/// `bytes`: quanto o resultado deve ocupar, por alto.
pub fn conferir_espaco(bytes: u64, pastas: [&Path; 2]) -> Resultado<()> {
    // Uma folga para o sistema respirar.
    let preciso = bytes.saturating_add(100_000_000);
    for p in pastas {
        if let Some(livre) = espaco_livre(p).filter(|&l| l < preciso) {
            return erro(
                "disco",
                format!(
                    "Falta espaço no disco. Preciso de {} MB livres e há {} MB. Não comecei.",
                    preciso.div_ceil(1_000_000),
                    livre / 1_000_000
                ),
            );
        }
    }
    Ok(())
}

/// Apaga o provisório quando sai de cena, por qualquer caminho.
pub struct Provisorio(pub PathBuf);
impl Provisorio {
    /// Um nome que nenhuma outra tarefa usa.
    pub fn em(temporarios: &Path, tarefa: &str) -> Self {
        static CONTA: AtomicU32 = AtomicU32::new(0);
        let n = CONTA.fetch_add(1, Ordering::Relaxed);
        Provisorio(temporarios.join(format!("{tarefa}-{}-{n}.pdf", std::process::id())))
    }
}
impl Drop for Provisorio {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Duas linhas de trabalho ficam livres para o resto do computador.
pub fn linhas(paginas: i32) -> usize {
    let nucleos = std::thread::available_parallelism().map_or(4, |n| n.get());
    nucleos
        .saturating_sub(2)
        .clamp(1, 8)
        .min(paginas.max(1) as usize)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::Pasta;

    #[test]
    fn nome_da_copia() {
        let n = |o: &str, vez| nome_do_resultado(Path::new(o), " (OCR)", "pdf", vez);
        assert_eq!(n("/a/Tese.PDF", 1), ("Tese (OCR).pdf".into(), false));
        assert_eq!(n("Tese (OCR).pdf", 2).0, "Tese (OCR) (2).pdf");
        assert_eq!(n("Tese (OCR) (2).pdf", 1).0, "Tese (OCR).pdf");
        assert_eq!(n("Tese (2).pdf", 1).0, "Tese (2) (OCR).pdf");
        let (longo, cortou) = n(&format!("{}.pdf", "ç".repeat(125)), 1);
        assert!(cortou && longo.len() <= 255 && longo.ends_with("ç (OCR).pdf"));
        let n = |o: &str, m, tipo, vez| nome_do_resultado(Path::new(o), m, tipo, vez).0;
        let c = " (compactado)";
        assert_eq!(
            n("Tese (OCR).pdf", c, "pdf", 1),
            "Tese (OCR) (compactado).pdf"
        );
        assert_eq!(
            n("Tese (compactado) (3).pdf", c, "pdf", 2),
            "Tese (compactado) (2).pdf"
        );
        assert_eq!(n("Tese.pdf", "", "md", 1), "Tese.md");
        assert_eq!(n("Tese.pdf", "", "md", 2), "Tese (2).md");
    }

    #[test]
    fn marcas_no_meio_de_dois_blocos() {
        let p = Pasta::nova("marcas");
        let olha = |t: &str| {
            for folga in [0, (1 << 20) - 5] {
                p.arquivo("m.pdf", &(" ".repeat(folga) + t));
                let m = marcas(&p.0.join("m.pdf")).unwrap();
                let tem = [m.assinado, m.pdfa, m.geracoes];
                if tem != [t.contains("Byte"), t.contains("pdfa"), t.contains(" 1 obj")] {
                    return false;
                }
            }
            true
        };
        for t in ["/ByteRange [", "xmlns:pdfaid=", "12 1 obj", "12 0 obj", "x"] {
            assert!(olha(t), "{t}");
        }
    }

    #[test]
    fn disco_cheio_recusa_antes() {
        let p = Pasta::nova("disco");
        let falta = conferir_espaco(u64::MAX / 2, [&p.0, &p.0]).unwrap_err();
        assert_eq!(falta.codigo, "disco");
        assert!(espaco_livre(&p.0).unwrap() > 0);
    }
}
