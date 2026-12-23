//! Barra de menus do Mac, em português. Sem o menu Editar, Command + C e Command + V não funcionam.

use tauri::menu::{AboutMetadata, Menu, PredefinedMenuItem as Item, Submenu};
use tauri::{AppHandle, Wry};

pub fn criar(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let nome = "Rato de Biblioteca";
    // Créditos da janela "Sobre". A frase do Independent JPEG Group é exigida pela licença.
    let sobre = AboutMetadata {
        copyright: Some("© 2026 Bernardo Diniz Accioli de Vasconcellos. Licença MIT.".into()),
        credits: Some(
            "Feito com Tesseract, Leptonica, PaddleOCR (PP-OCRv5), PDFium e lopdf. \
             A compactação usa, em parte, o trabalho do Independent JPEG Group. \
             No Mac, usa também o leitor de texto do macOS.\n\n\
             Maître Gallus é emprestado pela Legálica, outro projeto do autor, disponível em legalica.com.br.\n\n\
             ratodebiblioteca.com.br"
                .into(),
        ),
        ..Default::default()
    };
    let programa = Submenu::with_items(
        app,
        nome,
        true,
        &[
            &Item::about(app, Some(&format!("Sobre o {nome}")), Some(sobre))?,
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
