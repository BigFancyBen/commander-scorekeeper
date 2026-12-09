# Releases a new version: sets it in Cargo.toml, commits, tags vX.Y.Z and
# pushes. The tag starts .github/workflows/release.yml, which builds the
# installer and publishes the GitHub release that installed copies update to.
#
#   .\scripts\release.ps1 0.2.0
param([Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must look like 1.2.3, got '$Version'" }
if ((git branch --show-current) -ne 'main') { throw 'Release from main.' }
if (git status --porcelain) { throw 'Commit or discard your changes first.' }
git fetch -q origin
if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { throw 'main is not the same as origin/main: pull or push first.' }
if (git tag --list "v$Version") { throw "v$Version already exists." }

$toml = Get-Content Cargo.toml -Raw
$toml = $toml -replace '(?m)^version = "[^"]+"', "version = `"$Version`""
[IO.File]::WriteAllText("$root\Cargo.toml", $toml)
# Refresh Cargo.lock's copy of the version (build scripts write to stderr).
cmd /c "cargo update -p commander --offline 2>&1" | Out-Null

git add Cargo.toml Cargo.lock
git commit -q -m "chore: release v$Version"
git tag "v$Version"
git push -q origin main "v$Version"
Write-Host "Pushed v$Version. The release appears when the workflow finishes:"
Write-Host "  https://github.com/BigFancyBen/commander-scorekeeper/actions"
