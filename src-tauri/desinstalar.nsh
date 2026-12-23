; O que o desinstalador do Windows apaga além do programa: a chave do registro com o lugar da instalação e a pasta
; que versões de teste antigas deixavam em %LOCALAPPDATA%. Numa atualização, nada disto roda.
; A pasta "Rato de Biblioteca" da pessoa, com ajustes e histórico, não é tocada: quem decide é ela.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
    SetShellVarContext current
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
  ${EndIf}
!macroend
