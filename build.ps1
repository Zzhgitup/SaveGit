$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Invoke-BuildStep([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed ($LASTEXITCODE)" }
}

Invoke-BuildStep npm.cmd @('--prefix', 'ui', 'ci')
Invoke-BuildStep npm.cmd @('--prefix', 'ui', 'run', 'build')
Invoke-BuildStep go @('run','github.com/akavel/rsrc@v0.10.2','-arch','amd64','-ico','docs/icon.ico','-manifest','docs/windows.manifest','-o','resources_windows_amd64.syso')
Invoke-BuildStep go @('test', './...')
Invoke-BuildStep go @('build','-trimpath','-buildvcs=false','-tags','desktop,production','-ldflags','-s -w -H windowsgui','-o','out/SaveGit.exe','.')
Get-FileHash ./out/SaveGit.exe -Algorithm SHA256
