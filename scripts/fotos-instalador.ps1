# Fotografa as janelas do instalador e do desinstalador, passando por elas como uma pessoa faria. Só para a máquina de teste.
param([string]$Instaladores, [string]$Pasta)
$teclado = New-Object -ComObject WScript.Shell
$leve = Get-ChildItem $Instaladores -Recurse -Filter '*_leve.exe' | Select-Object -First 1
$instalado = Join-Path $env:LOCALAPPDATA 'Rato de Biblioteca'
function Foto($nome) { Start-Sleep 2; ./scripts/provas-windows.ps1 -Pasta $Pasta -Nome $nome | Out-Null; "foto $nome" }
function Tecla($t) { $null = $teclado.AppActivate('Rato de Biblioteca'); Start-Sleep -Milliseconds 400; $teclado.SendKeys($t) }

Start-Process $leve.FullName; Start-Sleep 5
$null = $teclado.AppActivate('Rato de Biblioteca'); Foto 'instalador-1-boas-vindas'
Tecla '{ENTER}'; Foto 'instalador-2-pasta'
Tecla '{ENTER}'; Start-Sleep 12; Foto 'instalador-3-andamento'
Tecla '{ENTER}'; Foto 'instalador-4-fim'
Tecla '{ENTER}'; Start-Sleep 6; Foto 'instalador-5-app-aberto'
Get-Process rato-de-biblioteca -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2

Start-Process $leve.FullName; Start-Sleep 5; Foto 'instalador-6-de-novo'
Tecla '{ENTER}'; Foto 'instalador-7-ja-instalado'
Get-Process | Where-Object { $_.Path -eq $leve.FullName } | Stop-Process -Force; Start-Sleep 2

Start-Process (Join-Path $instalado 'uninstall.exe'); Start-Sleep 5; Foto 'desinstalador-1'
Tecla '{ENTER}'; Start-Sleep 6; Foto 'desinstalador-2'
"Programa ainda instalado: $(Test-Path (Join-Path $instalado 'rato-de-biblioteca.exe'))"
exit 0
