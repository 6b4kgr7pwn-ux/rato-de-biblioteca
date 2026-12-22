// No Windows, impede que uma janela preta de terminal abra junto com o app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod janela;
#[cfg(target_os = "macos")]
mod menu;

fn main() {
    let app = tauri::Builder::default().setup(|app| {
        #[cfg(target_os = "macos")]
        app.set_menu(menu::criar(app.handle())?)?;
        janela::criar(app)?;
        Ok(())
    });

    // Só na versão de desenvolvimento: repete no terminal os erros da página.
    #[cfg(debug_assertions)]
    let app = app.invoke_handler(tauri::generate_handler![janela::diagnostico]);

    app.run(tauri::generate_context!())
        .expect("não foi possível abrir o Rato de Biblioteca");
}
