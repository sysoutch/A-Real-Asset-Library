# Installs the app, starts it and waits until it has made its database.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
$patience = 60

$install = Start-Process $Setup -ArgumentList '/S' -Wait -PassThru
if ($install.ExitCode) { throw "The installer ended with $($install.ExitCode)." }
$app = Join-Path $env:LOCALAPPDATA 'A Real Asset Library\a-real-asset-library.exe'
if (-not (Test-Path $app)) { throw "The installer did not write $app." }

$env:ASSET_LIBRARY_DATA = Join-Path $env:RUNNER_TEMP 'library'
$running = Start-Process $app -PassThru
try {
    $end = (Get-Date).AddSeconds($patience)
    while (-not (Test-Path "$env:ASSET_LIBRARY_DATA\library.db")) {
        if ($running.HasExited) { throw "The app closed by itself with $($running.ExitCode)." }
        if ((Get-Date) -gt $end) { throw 'The app made no database.' }
        Start-Sleep 1
    }
    Start-Sleep 5
    if ($running.HasExited) { throw "The app closed by itself with $($running.ExitCode)." }
} finally {
    if (-not $running.HasExited) { $running.Kill() }
}
Write-Host 'The app installs and starts.'
