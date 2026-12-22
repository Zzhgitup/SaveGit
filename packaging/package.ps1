# Run after build.ps1. Keep application files separate from the per-user library.
param([string]$Compiler = 'ISCC.exe')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$version = (Get-Content ui/package.json -Raw | ConvertFrom-Json).version
$name = "SaveGit-$version-Windows-x64"
$release = Join-Path $PWD 'out/release'
New-Item -Type Directory -Force -Path $release | Out-Null
& $Compiler /Qp packaging/SaveGit.iss
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup compilation failed' }
$setup = Join-Path $release "$name-Setup.exe"
$portable = Join-Path $release "$name-Portable.zip"
Compress-Archive -Path out/SaveGit.exe, LICENSE, THIRD_PARTY_NOTICES.txt -DestinationPath $portable -Force
$checksums = foreach ($file in @($setup,$portable)) {
    $hash = Get-FileHash -Algorithm SHA256 -LiteralPath $file
    '{0}  {1}' -f $hash.Hash.ToLowerInvariant(), (Split-Path $file -Leaf)
}
$checksums | Set-Content -Encoding ascii -Path (Join-Path $release 'SHA256SUMS.txt')
