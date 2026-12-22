# Junta o que ajuda a entender uma falha no Windows: foto da tela inteira, processos e versão do WebView2.
param([string]$Pasta, [string]$Nome = 'tela')
New-Item -ItemType Directory -Force $Pasta | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$area = [System.Windows.Forms.SystemInformation]::VirtualScreen
$foto = New-Object System.Drawing.Bitmap $area.Width, $area.Height
$tela = [System.Drawing.Graphics]::FromImage($foto)
$tela.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
$foto.Save((Join-Path (Resolve-Path $Pasta) "$Nome.png"))
"Sessão: $([Environment]::UserInteractive), tela $($area.Width) x $($area.Height)"
foreach ($c in 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', 'HKCU:\Software') {
  $v = Get-ItemProperty "$c\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue
  if ($v) { "WebView2: $($v.pv) em $c" }
}
Get-CimInstance Win32_Process -Filter "Name='rato-de-biblioteca.exe' OR Name='msedgewebview2.exe'" |
  ForEach-Object { "{0} {1} pai {2}: {3}" -f $_.ProcessId, $_.Name, $_.ParentProcessId, $_.CommandLine }
Get-NetTCPConnection -State Listen -LocalPort 9222 -ErrorAction SilentlyContinue | ForEach-Object { "Porta 9222 aberta em $($_.LocalAddress), processo $($_.OwningProcess)" }
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'Application Error', 'Windows Error Reporting'; StartTime = (Get-Date).AddMinutes(-5) } -ErrorAction SilentlyContinue |
  Select-Object -First 5 | ForEach-Object { "Evento: $($_.Message)" }
