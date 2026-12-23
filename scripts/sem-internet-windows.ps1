# O aceite da etapa 7: instalar sem internet, em um computador que não tem o WebView2.
# Só para a máquina de teste: remove o WebView2, fecha a saída para a rede e apaga a pasta do app da pessoa.
param([string]$Instaladores)
$guid = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$chaves = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate', 'HKCU:\Software\Microsoft\EdgeUpdate'
$instalado = Join-Path $env:LOCALAPPDATA 'Rato de Biblioteca'
$exe = Join-Path $instalado 'rato-de-biblioteca.exe'
$pasta = Join-Path $env:USERPROFILE 'Rato de Biblioteca'
$script:falhas = 0
function Confere($ok, $texto) { if ($ok) { "ok     $texto" } else { "FALHOU $texto"; $script:falhas++ } }
function WebView2 { foreach ($c in $chaves) { $v = (Get-ItemProperty "$c\Clients\$guid" -ErrorAction SilentlyContinue).pv; if ($v) { $v } } }
function TemRede { foreach ($s in 'https://www.microsoft.com', 'https://go.microsoft.com', 'https://github.com') { curl.exe -s -o NUL -m 6 $s; if ($LASTEXITCODE -eq 0) { return $true } }; return $false }

"Sistema: $((Get-CimInstance Win32_OperatingSystem).Caption), versão $([Environment]::OSVersion.Version)"
$leve = Get-ChildItem $Instaladores -Recurse -Filter '*_leve.exe' | Select-Object -First 1
$completo = Get-ChildItem $Instaladores -Recurse -Filter '*_completo.exe' | Select-Object -First 1

"WebView2 antes: $(WebView2)"
Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force
$webview = Join-Path ${env:ProgramFiles(x86)} 'Microsoft\EdgeWebView'
$setup = Get-ChildItem "$webview\Application\*\Installer\setup.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($setup) { Start-Process $setup.FullName -ArgumentList '--uninstall --msedgewebview --system-level --force-uninstall' -Wait }
foreach ($c in $chaves) { Remove-Item "$c\Clients\$guid", "$c\ClientState\$guid" -Recurse -Force -ErrorAction SilentlyContinue }
Remove-Item $webview -Recurse -Force -ErrorAction SilentlyContinue
Confere (-not (WebView2) -and -not (Test-Path "$webview\Application")) 'o computador de teste ficou sem o WebView2'

# A saída para a rede fecha para todos os programas, menos o que liga esta máquina ao GitHub.
Confere (TemRede) 'antes, havia internet'
$agentes = Get-Process | Where-Object { $_.Path -and $_.ProcessName -match '^Runner\.|hosted-compute|provjobd' } | ForEach-Object { $_.Path -replace '^\\\\\?\\', '' } | Where-Object { Test-Path $_ } | Sort-Object -Unique
"Ligam esta máquina ao GitHub: $($agentes -join '; ')"
Get-NetFirewallRule -Direction Outbound -Enabled True -Action Allow | Disable-NetFirewallRule
# O firewall recusa alguns caminhos (nome curto, arquivo sem .exe). Os dois que importam são os Runner.
foreach ($a in $agentes) { try { New-NetFirewallRule -DisplayName "teste $a" -Direction Outbound -Program $a -Action Allow | Out-Null } catch { "       sem regra para $a" } }
New-NetFirewallRule -DisplayName 'teste nomes' -Direction Outbound -Program "$env:SystemRoot\System32\svchost.exe" -Service Dnscache -Action Allow | Out-Null
Set-NetFirewallProfile -All -Enabled True -DefaultOutboundAction Block
try {
  Confere (-not (TemRede)) 'a internet está cortada'

  $r = Start-Process $leve.FullName -ArgumentList '/S' -Wait -PassThru
  Confere ($r.ExitCode -ne 0 -and -not (Test-Path $exe)) "sem o WebView2, o instalador leve recusa e não instala nada (saída $($r.ExitCode))"

  $relogio = [Diagnostics.Stopwatch]::StartNew()
  $r = Start-Process $completo.FullName -ArgumentList '/S' -Wait -PassThru
  Confere ($r.ExitCode -eq 0 -and (Test-Path $exe)) "o instalador completo instala sem internet (saída $($r.ExitCode), $([int]$relogio.Elapsed.TotalSeconds) s)"
  Confere ([bool](WebView2)) "e traz o WebView2: $(WebView2)"

  $chave = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
  New-Item $chave -Force | Out-Null
  Set-ItemProperty $chave -Name 'rato-de-biblioteca.exe' -Value '--remote-debugging-port=9222'
  node scripts/conferir-windows.mjs $exe fotos-sem-internet
  Confere ($LASTEXITCODE -eq 0) 'renomear, OCR, compactar e o resto funcionam sem internet'
  Confere (-not (TemRede)) 'a internet continuou cortada até o fim'
} finally {
  Set-NetFirewallProfile -All -DefaultOutboundAction Allow
}

# Na desinstalação, a caixa "Apagar também os ajustes e o histórico de nomes". Um arquivo da pessoa na mesma pasta fica.
$dela = Join-Path $pasta 'meu arquivo.txt'
Set-Content $dela 'x'
Start-Process (Join-Path $instalado 'uninstall.exe') -ArgumentList '/S /DELETEAPPDATA' -Wait
for ($i = 0; $i -lt 60 -and (Test-Path $instalado); $i++) { Start-Sleep -Milliseconds 500 }
Start-Sleep 2
Confere ((Get-ChildItem $pasta -Force -ErrorAction SilentlyContinue).Name -eq 'meu arquivo.txt') "com a caixa marcada, o desinstalador apaga o que é do app e deixa o que é da pessoa: $((Get-ChildItem $pasta -Force -ErrorAction SilentlyContinue).Name -join ', ')"
if ($script:falhas) { "`n$script:falhas problema(s) sem internet"; exit 1 }
"`nInstalou e funcionou sem internet"
exit 0
