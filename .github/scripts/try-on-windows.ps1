# Installs the older version, updates it, starts the app and waits until it has made
# its database. An update that cannot replace the program has to say so.
param(
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Older,
    [string]$Name = 'A Real Asset Library'
)
$ErrorActionPreference = 'Stop'
$patience = 60
# The installer waits for 20 seconds until it gives up.
$block = 5

$app = Join-Path $env:LOCALAPPDATA "$Name\a-real-asset-library.exe"
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Name"
$env:ASSET_LIBRARY_DATA = Join-Path ($env:RUNNER_TEMP ?? $env:TEMP) "library-$PID"
$before = (Get-Item $Older).VersionInfo.FileVersion
$after = (Get-Item $Setup).VersionInfo.FileVersion
if ($before -eq $after) { throw "Both installers are for $after, so nothing would be updated." }

function Start-Setup([string]$File) {
    $install = Start-Process $File -ArgumentList '/S' -PassThru
    # Without asking for it now, the exit code is not known later.
    $null = $install.Handle
    $install
}

function Wait-Setup($Install) {
    if (-not $Install.WaitForExit($patience * 1000)) { $Install.Kill(); throw 'The installer does not end.' }
    $Install.ExitCode
}

function Assert-Version([string]$Version, [string]$When) {
    if (-not (Test-Path $app)) { throw "${When}: there is no $app." }
    $program = (Get-Item $app).VersionInfo.FileVersion
    $listed = (Get-ItemProperty $entry).DisplayVersion
    if ($program -ne $Version -or $listed -ne $Version) {
        throw "${When}: the program is $program and Windows lists $listed, but both should be $Version."
    }
    Write-Host "${When}: $Version"
}

# Nobody may write the program, and there is no process that the installer could close.
function Block-Program { icacls $app /deny '*S-1-1-0:(WD,AD)' | Out-Null; if ($LASTEXITCODE) { throw 'icacls failed.' } }
function Unblock-Program { icacls $app /remove:d '*S-1-1-0' | Out-Null; if ($LASTEXITCODE) { throw 'icacls failed.' } }

function Install-Older {
    $code = Wait-Setup (Start-Setup $Older)
    if ($code) { throw "The older installer ended with $code." }
    Assert-Version $before 'Older version installed'
}

function Start-App {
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
    } catch {
        if (-not $running.HasExited) { $running.Kill() }
        throw
    }
    $running
}

Install-Older
Block-Program
try { $code = Wait-Setup (Start-Setup $Setup) } finally { Unblock-Program }
if (-not $code) { throw 'The installer could not replace the program, but reported success.' }
Assert-Version $before 'Program blocked for good, old version kept'

Block-Program
try {
    $install = Start-Setup $Setup
    Start-Sleep $block
    if ($install.HasExited) { throw 'The installer did not wait until the program can be replaced.' }
} finally { Unblock-Program }
$code = Wait-Setup $install
if ($code) { throw "The installer ended with $code." }
Assert-Version $after 'Program blocked for a moment'

Install-Older
$running = Start-App
$code = Wait-Setup (Start-Setup $Setup)
if ($code) { throw "The installer ended with $code." }
Assert-Version $after 'Updated while the app was open'
if (-not $running.WaitForExit(5000)) { $running.Kill(); throw 'The older app still runs after the update.' }

# With the library of the older version.
$running = Start-App
$running.Kill()
Write-Host 'The app updates and starts.'
