// No Windows, impede que uma janela preta de terminal abra junto com o app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arquivos;
mod erro;
mod janela;
#[cfg(target_os = "macos")]
mod menu;
mod paginas;
mod renomear;
#[cfg(test)]
mod testes;
mod trabalho;

use tauri::{Manager, WindowEvent};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_menu(menu::criar(app.handle())?)?;
            app.manage(arquivos::Estado::novo(&app.path().home_dir()?));
            janela::criar(app)?;
            Ok(())
        })
        .on_window_event(|janela, evento| {
            if let WindowEvent::DragDrop(e) = evento {
                arquivos::arrastar(janela.app_handle(), e);
            }
        })
        .invoke_handler(tauri::generate_handler![
            arquivos::inicio,
            arquivos::escolher,
            arquivos::subpastas,
            arquivos::tirar,
            arquivos::detalhes,
            arquivos::pagina,
            arquivos::texto,
            arquivos::vizinhos,
            arquivos::renomear,
            arquivos::desfazer,
            arquivos::historico,
            arquivos::gravar_ajustes,
            arquivos::guardado,
            arquivos::abrir_pasta,
            // Só na versão de desenvolvimento: repete no terminal os erros da página.
            #[cfg(debug_assertions)]
            janela::diagnostico,
        ])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir o Rato de Biblioteca");
}
