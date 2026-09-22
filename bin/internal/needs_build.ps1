# Prints 1 when the `crust` tool has to be built again: it is missing, or one
# of the SDK's own sources is newer than it. Used by bin\crust.bat.
param([string]$Cli, [string]$Sources)

if (-not (Test-Path -LiteralPath $Cli)) { Write-Output 1; exit }

$tool = Get-Item -LiteralPath $Cli
$newest = Get-ChildItem -LiteralPath $Sources -Recurse -File -Include *.rs, *.toml |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1

if ($newest -and $newest.LastWriteTime -gt $tool.LastWriteTime) { Write-Output 1 } else { Write-Output 0 }
