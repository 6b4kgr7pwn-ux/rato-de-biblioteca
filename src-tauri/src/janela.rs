//! A janela do app: uma só, sem barra nativa duplicada e sem saída para a internet.

use tauri::webview::NewWindowResponse;
use tauri::{App, Url, WebviewUrl, WebviewWindowBuilder};

/// Endereços internos do app. No Mac é `tauri://localhost`; no Windows, `http://tauri.localhost`,
/// que o próprio app responde e nunca chega à rede.
fn endereco_interno(url: &Url) -> bool {
    let local = url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost");
    // `npm run tauri dev` serve a interface por um endereço da própria máquina.
    let desenvolvimento =
        cfg!(debug_assertions) && matches!(url.host_str(), Some("127.0.0.1") | Some("localhost"));
    local || desenvolvimento
}

pub fn criar(app: &App) -> tauri::Result<()> {
    let janela = WebviewWindowBuilder::new(app, "principal", WebviewUrl::default())
        .title("Rato de Biblioteca")
        .inner_size(1000.0, 700.0)
        .min_inner_size(840.0, 600.0)
        // Em tela pequena, a janela já nasce do tamanho que cabe, sem passar por trás da barra de tarefas.
        // A folga cobre a borda invisível de 8 pontos que o Windows põe em volta.
        .prevent_overflow_with_margin(tauri::LogicalSize::new(32.0, 32.0))
        .center()
        // Nada do que a página guarda fica no disco depois de fechar.
        .incognito(true)
        .general_autofill_enabled(false)
        .on_navigation(endereco_interno)
        .on_new_window(|_, _| NewWindowResponse::Deny);

    // Mac: os três botões do sistema ficam sobre a barra azul do app.
    #[cfg(target_os = "macos")]
    let janela = janela
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(14.0, 18.0));

    // Windows: a barra do sistema sai, e a do app traz minimizar, maximizar e fechar.
    #[cfg(not(target_os = "macos"))]
    let janela = janela.decorations(false).shadow(true);

    #[cfg(debug_assertions)]
    let janela = janela.initialization_script(include_str!("diagnostico.js"));

    let _janela = janela.build()?;

    // Só na versão de desenvolvimento: `scripts/conferir-mac.mjs` usa isto para conferir o app sozinho.
    #[cfg(debug_assertions)]
    if let Some(roteiro) =
        std::env::var_os("RATO_ROTEIRO").and_then(|r| std::fs::read_to_string(r).ok())
    {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let _ = _janela.eval(roteiro);
        });
    }
    Ok(())
}

#[cfg(debug_assertions)]
#[tauri::command]
pub fn diagnostico(mensagem: String) {
    eprintln!("[página] {mensagem}");
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_enderecos_internos() {
        let ok = |s: &str| endereco_interno(&Url::parse(s).unwrap());
        assert!(ok("tauri://localhost/index.html"));
        assert!(ok("http://tauri.localhost/index.html#info"));
        for fora in [
            "https://example.com/",
            "http://tauri.localhost.example.com/",
            "file:///etc/hosts",
            "data:text/html,x",
        ] {
            assert!(!ok(fora), "{fora}");
        }
    }
}
