# Fotografa as janelas do instalador e do desinstalador, passando por elas como uma pessoa faria. Só para a máquina de teste.
param([string]$Instaladores, [string]$Pasta)
$teclado = New-Object -ComObject WScript.Shell
$leve = Get-ChildItem $Instaladores -Recurse -Filter '*_leve.exe' | Select-Object -First 1
$instalado = Join-Path $env:LOCALAPPDATA 'Rato de Biblioteca'
function Foto($nome) { Start-Sleep 2; ./scripts/provas-windows.ps1 -Pasta $Pasta -Nome $nome | Out-Null; "foto $nome" }
# Segundos até a barra azul do app aparecer no alto da janela. Antes disso, a janela está vazia.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$ponto = New-Object Drawing.Bitmap 1, 1
$lapis = [Drawing.Graphics]::FromImage($ponto)
function Abriu($relogio, $nome) {
  $fotos = 1, 3, 6, 12, 25
  while ($relogio.Elapsed.TotalSeconds -lt 60) {
    $lapis.CopyFromScreen(512, 34, 0, 0, $ponto.Size); $c = $ponto.GetPixel(0, 0)
    if ($c.B -gt 90 -and $c.R -lt 50 -and $c.G -lt 50) { return "ok     ${nome}: a tela apareceu em {0:N1} s" -f $relogio.Elapsed.TotalSeconds }
    if ($fotos -and $relogio.Elapsed.TotalSeconds -gt $fotos[0]) { ./scripts/provas-windows.ps1 -Pasta $Pasta -Nome "$nome-$($fotos[0])s" | Out-Null; $fotos = @($fotos | Select-Object -Skip 1) }
    Start-Sleep -Milliseconds 100
  }
  $script:falhas++; ./scripts/provas-windows.ps1 -Pasta $Pasta -Nome "$nome-nao-abriu" | Select-String 'pai|WebView2|Evento' | ForEach-Object { "       $_" }
  "FALHOU ${nome}: a tela não apareceu em 60 s"
}
$script:falhas = 0
function Tecla($t) { $null = $teclado.AppActivate('Rato de Biblioteca'); Start-Sleep -Milliseconds 400; $teclado.SendKeys($t) }

Start-Process $leve.FullName; Start-Sleep 5
$null = $teclado.AppActivate('Rato de Biblioteca'); Foto 'instalador-1-boas-vindas'
Tecla '{ENTER}'; Foto 'instalador-2-pasta'
Tecla '{ENTER}'; Start-Sleep 12; Foto 'instalador-3-andamento'
Tecla '{ENTER}'; Foto 'instalador-4-fim'
Tecla '{ENTER}'; Abriu ([Diagnostics.Stopwatch]::StartNew()) 'app-pelo-instalador'; Foto 'instalador-5-app-aberto'
Get-Process rato-de-biblioteca -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3
# De novo, como quem clica no atalho: o Explorer abre o app sem poder de administrador.
foreach ($vez in 2, 3) {
  Start-Process explorer.exe "`"$(Join-Path $instalado 'rato-de-biblioteca.exe')`""
  Abriu ([Diagnostics.Stopwatch]::StartNew()) "app-pelo-atalho-$vez"
  Get-Process rato-de-biblioteca -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3
}

Start-Process $leve.FullName; Start-Sleep 5; Foto 'instalador-6-de-novo'
Tecla '{ENTER}'; Foto 'instalador-7-ja-instalado'
Get-Process | Where-Object { $_.Path -eq $leve.FullName } | Stop-Process -Force; Start-Sleep 2

Start-Process (Join-Path $instalado 'uninstall.exe'); Start-Sleep 5; Foto 'desinstalador-1'
Tecla '{ENTER}'; Start-Sleep 6; Foto 'desinstalador-2'
"Programa ainda instalado: $(Test-Path (Join-Path $instalado 'rato-de-biblioteca.exe'))"
exit $script:falhas
