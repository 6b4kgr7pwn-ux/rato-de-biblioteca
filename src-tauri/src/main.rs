// No Windows, impede que uma janela preta de terminal abra junto com o app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acordado;
mod acrescimo;
mod arquivos;
mod camada;
mod compactar;
mod copia;
mod cru;
mod equipe;
mod erro;
mod exportar;
mod fusao;
mod imagem;
mod janela;
mod leitor;
mod lupa;
#[cfg(target_os = "macos")]
mod menu;
mod ocr;
mod paginas;
mod passeio;
mod pdf;
mod renomear;
mod restos;
#[cfg(test)]
mod testes;
mod trabalho;
mod visao;

use tauri::{Emitter, Manager, RunEvent, WindowEvent};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_menu(menu::criar(app.handle())?)?;
            restos::limpar(&app.config().identifier);
            app.manage(arquivos::Estado::novo(&app.path().home_dir()?));
            janela::criar(app)?;
            Ok(())
        })
        .on_window_event(|janela, evento| match evento {
            WindowEvent::DragDrop(e) => arquivos::arrastar(janela.app_handle(), e),
            // No meio de uma tarefa, a tela pergunta antes de fechar.
            WindowEvent::CloseRequested { api, .. }
                if janela.state::<arquivos::Estado>().ocupado() =>
            {
                api.prevent_close();
                let _ = janela.emit("fechar", ());
            }
            _ => {}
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
            arquivos::esvaziar,
            arquivos::abrir_pasta,
            arquivos::mostrar_pasta,
            arquivos::mostrar,
            ocr::examinar,
            ocr::fazer_ocr,
            ocr::parar,
            compactar::prever_compactacao,
            compactar::compactar,
            exportar::exportar_md,
            ocr::fechar,
            // Só na versão de desenvolvimento: repete no terminal os erros da página.
            #[cfg(debug_assertions)]
            janela::diagnostico,
        ])
        .build(tauri::generate_context!())
        .expect("não foi possível abrir o Rato de Biblioteca")
        .run(|app, evento| {
            // Command + Q fecha sem perguntar: a tarefa para e apaga os provisórios antes de o app sair.
            if let RunEvent::Exit = evento {
                let estado = app.state::<arquivos::Estado>();
                estado.encerrar();
                #[cfg(windows)]
                {
                    janela::apagar_arquivos(&estado.janela());
                    janela::contador::nosso().sair();
                }
                restos::limpar(&app.config().identifier);
            }
        });
}
