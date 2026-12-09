# Builds Commander and installs it for the current user with a Start menu
# shortcut (right-click it there to pin to the taskbar or Start).
# Run again after changes to update the installed copy.
$root = $PSScriptRoot

# cargo writes progress to stderr, which Windows PowerShell treats as an error
# under 'Stop', so build first and check the exit code instead.
cmd /c "cargo build --release --manifest-path `"$root\Cargo.toml`" 2>&1"
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
$ErrorActionPreference = 'Stop'

$dir = Join-Path $env:LOCALAPPDATA 'Programs\Commander'
$exe = Join-Path $dir 'Commander.exe'
New-Item -ItemType Directory -Force $dir | Out-Null
Get-Process -Name Commander -ErrorAction SilentlyContinue |
  Where-Object { $_.Path -eq $exe } | Stop-Process -Force
Copy-Item "$root\target\release\commander.exe" $exe -Force

$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Commander.lnk'
$shell = New-Object -ComObject WScript.Shell
$s = $shell.CreateShortcut($lnk)
$s.TargetPath = $exe
$s.WorkingDirectory = $dir
$s.IconLocation = "$exe,0"
$s.Description = 'Commander'
$s.Save()

Write-Host "Installed $exe"
Write-Host "Shortcut  $lnk"
