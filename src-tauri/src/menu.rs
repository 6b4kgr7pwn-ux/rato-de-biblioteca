//! Barra de menus do Mac, em português. Sem o menu Editar, Command + C e Command + V não funcionam.

use tauri::menu::{Menu, PredefinedMenuItem as Item, Submenu};
use tauri::{AppHandle, Wry};

pub fn criar(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let nome = "Rato de Biblioteca";
    let programa = Submenu::with_items(
        app,
        nome,
        true,
        &[
            &Item::about(app, Some(&format!("Sobre o {nome}")), None)?,
            &Item::separator(app)?,
            &Item::hide(app, Some(&format!("Ocultar {nome}")))?,
            &Item::hide_others(app, Some("Ocultar outros"))?,
            &Item::show_all(app, Some("Mostrar tudo"))?,
            &Item::separator(app)?,
            &Item::quit(app, Some(&format!("Encerrar {nome}")))?,
        ],
    )?;
    let editar = Submenu::with_items(
        app,
        "Editar",
        true,
        &[
            &Item::undo(app, Some("Desfazer"))?,
            &Item::redo(app, Some("Refazer"))?,
            &Item::separator(app)?,
            &Item::cut(app, Some("Recortar"))?,
            &Item::copy(app, Some("Copiar"))?,
            &Item::paste(app, Some("Colar"))?,
            &Item::select_all(app, Some("Selecionar tudo"))?,
        ],
    )?;
    let janela = Submenu::with_items(
        app,
        "Janela",
        true,
        &[
            &Item::minimize(app, Some("Minimizar"))?,
            &Item::maximize(app, Some("Ampliar"))?,
            &Item::fullscreen(app, Some("Tela cheia"))?,
            &Item::separator(app)?,
            &Item::close_window(app, Some("Fechar"))?,
        ],
    )?;
    Menu::with_items(app, &[&programa, &editar, &janela])
}
