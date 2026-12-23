; O que o Rato acrescenta ao instalador do Windows.

; Textos das páginas prontas do instalador, que em português diziam "pra" e falavam em "aplicativos".
!define MUI_WELCOMEPAGE_TITLE "Instalar o Rato de Biblioteca"
!define MUI_WELCOMEPAGE_TEXT "Ele faz OCR, compacta e dá nome aos seus PDFs no padrão da ABNT, tudo sem internet.$\r$\n$\r$\nClique em Próximo para continuar."
!define MUI_DIRECTORYPAGE_TEXT_TOP "O Rato de Biblioteca vai para a pasta abaixo. Se não tiver motivo para mudar, clique em Próximo."
!define MUI_FINISHPAGE_TITLE "Pronto"
!define MUI_FINISHPAGE_TEXT "O Rato de Biblioteca foi instalado.$\r$\n$\r$\nClique em Concluir para fechar o instalador."
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o Rato de Biblioteca"
!define MUI_UNCONFIRMPAGE_TEXT_TOP "O Rato de Biblioteca será removido da pasta abaixo. Seus PDFs ficam onde estão."

; O instalador leve não traz o WebView2, a peça do Windows que desenha a tela do app. Se ela faltar, avisa e não
; instala nada, em vez de deixar um app que não abre. No completo, a peça já terá sido instalada antes deste ponto.
!macro NSIS_HOOK_PREINSTALL
  !if "${INSTALLWEBVIEW2MODE}" == ""
    ${If} $Webview2Version == ""
    ${AndIf} $UpdateMode <> 1
      MessageBox MB_OK|MB_ICONINFORMATION "$(faltaWebview2)" /SD IDOK
      SetErrorLevel 2
      Abort "$(faltaWebview2)"
    ${EndIf}
  !endif
!macroend

; O que o desinstalador apaga além do programa: a chave do registro com o lugar da instalação e a pasta que versões de
; teste antigas deixavam em %LOCALAPPDATA%. Numa atualização, nada disto roda.
; Os ajustes e o histórico da pessoa só saem se ela marcar a caixa. Mesmo assim, apaga só o que é do app: se ela tiver
; guardado outro arquivo nessa pasta, ele fica.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
    SetShellVarContext current
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ; A busca do menu Iniciar guarda uma cópia do ícone de cada programa, com o identificador dele no nome, e não a
    ; apaga depois. Só sai a do Rato, em cada tamanho (100, 125, 150...).
    FindFirst $R0 $R1 "$LOCALAPPDATA\Packages\Microsoft*"
    ${DoWhile} $R1 != ""
      FindFirst $R2 $R3 "$LOCALAPPDATA\Packages\$R1\LocalState\AppIconCache\*"
      ${DoWhile} $R3 != ""
        Delete "$LOCALAPPDATA\Packages\$R1\LocalState\AppIconCache\$R3\br_ratodebiblioteca"
        FindNext $R2 $R3
      ${Loop}
      FindClose $R2
      FindNext $R0 $R1
    ${Loop}
    FindClose $R0
    ${If} $DeleteAppDataCheckboxState = 1
      RmDir /r "$PROFILE\Rato de Biblioteca\Temporários"
      Delete "$PROFILE\Rato de Biblioteca\ajustes.json"
      Delete "$PROFILE\Rato de Biblioteca\historico.json"
      Delete "$PROFILE\Rato de Biblioteca\danificado-*.json"
      RmDir "$PROFILE\Rato de Biblioteca"
    ${EndIf}
  ${EndIf}
!macroend
