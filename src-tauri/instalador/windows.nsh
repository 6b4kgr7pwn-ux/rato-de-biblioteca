; O que o Rato acrescenta ao instalador do Windows.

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
    ${If} $DeleteAppDataCheckboxState = 1
      RmDir /r "$PROFILE\Rato de Biblioteca\Temporários"
      Delete "$PROFILE\Rato de Biblioteca\ajustes.json"
      Delete "$PROFILE\Rato de Biblioteca\historico.json"
      Delete "$PROFILE\Rato de Biblioteca\danificado-*.json"
      RmDir "$PROFILE\Rato de Biblioteca"
    ${EndIf}
  ${EndIf}
!macroend
