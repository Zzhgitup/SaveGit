$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

function Invoke-BuildStep([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed ($LASTEXITCODE)" }
}

# Tauri embeds ui/dist at compile time. Build the WebAssembly application first.
Invoke-BuildStep npm.cmd @('--prefix', 'ui', 'ci')
Invoke-BuildStep npm.cmd @('--prefix', 'ui', 'run', 'build')
Invoke-BuildStep cargo @('test', '--locked')
Invoke-BuildStep cargo @('build', '--release', '--locked', '-p', 'savegit')
$meta = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Cannot locate Cargo target directory' }
New-Item -ItemType Directory -Force -Path out | Out-Null
Copy-Item (Join-Path $meta.target_directory 'release/savegit.exe') out/SaveGit.exe -Force
Get-FileHash ./out/SaveGit.exe -Algorithm SHA256
