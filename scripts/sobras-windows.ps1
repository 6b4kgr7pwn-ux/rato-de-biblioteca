# O aceite da etapa 5 no Windows: depois de usar, fechar, apagar a pasta e desinstalar, a busca no disco pelo nome e
# pelo identificador do app não acha nada. Só para a máquina de teste: apaga a pasta do app da pessoa.
param([switch]$SemDesinstalar) # quando o desinstalador já rodou
$falhas = 0
function Confere($ok, $texto) { if ($ok) { "ok     $texto" } else { "FALHOU $texto"; $script:falhas++ } }
$pasta = Join-Path $env:USERPROFILE 'Rato de Biblioteca'
$instalado = Join-Path $env:LOCALAPPDATA 'Rato de Biblioteca'

# O que sobrou da janela logo depois de fechar. Se algo ficar, some na próxima abertura; aqui só se mede.
$janela = Get-ChildItem (Join-Path $pasta 'Temporários') -Force -ErrorAction SilentlyContinue
"       Temporários depois de fechar: $(@($janela).Count) itens $(@($janela).Name -join ', ')"
Confere (-not (Test-Path (Join-Path $env:LOCALAPPDATA 'br.ratodebiblioteca'))) 'nenhuma pasta escondida em %LOCALAPPDATA%'

Remove-Item $pasta -Recurse -Force
Confere (-not (Test-Path $pasta)) 'a pasta do app pode ser apagada à mão'
if (-not $SemDesinstalar) { Start-Process (Join-Path $instalado 'uninstall.exe') -ArgumentList '/S' -Wait }
for ($i = 0; $i -lt 60 -and (Test-Path $instalado); $i++) { Start-Sleep -Milliseconds 500 }
Start-Sleep 2

# Não entra em atalhos de pasta: em algumas máquinas eles dão voltas e a busca não termina.
$modo = [IO.EnumerationOptions]::new()
$modo.RecurseSubdirectories = $true; $modo.IgnoreInaccessible = $true; $modo.AttributesToSkip = [IO.FileAttributes]::ReparsePoint
function Busca {
  foreach ($raiz in $env:USERPROFILE, $env:ProgramData, $env:PUBLIC) {
    foreach ($nome in '*ratodebiblioteca*', '*rato-de-biblioteca*', '*Rato de Biblioteca*') { [IO.Directory]::EnumerateFileSystemEntries($raiz, $nome, $modo) }
  }
}
# Antes, a prova de que a busca acha: um arquivo escondido, com o nome do app, numa pasta funda.
$isca = New-Item (Join-Path $env:LOCALAPPDATA 'Temp\isca\a\b\br.ratodebiblioteca.txt') -Force -Value 'x'
$isca.Attributes = 'Hidden'
Confere (@(Busca) -contains $isca.FullName) 'a busca acha um arquivo escondido de propósito'
Remove-Item (Join-Path $env:LOCALAPPDATA 'Temp\isca') -Recurse -Force
$relogio = [Diagnostics.Stopwatch]::StartNew()
$achados = @(Busca)
"       busca em $([int]$relogio.Elapsed.TotalSeconds) s"
Confere (-not $achados) "a busca no disco não acha nada $($achados -join '; ')"
$chaves = foreach ($raiz in 'HKCU:\Software', 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall') {
  Get-ChildItem $raiz -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match 'rato.?de.?biblioteca|ratodebiblioteca' } | ForEach-Object Name
}
Confere (-not $chaves) "o registro do Windows ficou sem chave do app $($chaves -join '; ')"
if ($falhas) { "`n$falhas problema(s) na desinstalação"; exit 1 }
"`nDesinstalou sem deixar nada"
exit 0
