# Only exercise a real install on a disposable GitHub-hosted machine.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Use an isolated GitHub-hosted Windows runner'
}
Set-Location (Split-Path $PSScriptRoot)
$compilerRoot = Join-Path $env:RUNNER_TEMP 'InnoSetup'
$compilerInstaller = Join-Path $env:RUNNER_TEMP 'innosetup-7.1.1-x64.exe'
$source = 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe'
Invoke-WebRequest $source -OutFile $compilerInstaller
if ((Get-FileHash $compilerInstaller).Hash -ne '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0') {
    throw 'Inno Setup installer checksum mismatch'
}
function Invoke-Setup([string]$File, [string]$Options) {
    $process = Start-Process -FilePath $File -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART $Options" -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$File exited with $($process.ExitCode)" }
}
Invoke-Setup $compilerInstaller ('/DIR="{0}" /ALLUSERS' -f $compilerRoot)
& ./packaging/package.ps1 -Compiler (Join-Path $compilerRoot 'ISCC.exe')

$program = Join-Path $env:LOCALAPPDATA 'Programs/SaveGit'
$library = Join-Path $env:LOCALAPPDATA 'SaveGit/Library'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'SaveGit.lnk'
if ((Test-Path $program) -or (Test-Path $library)) { throw 'Expected an unused test profile' }
New-Item -ItemType Directory -Path $library -Force | Out-Null
$marker = Join-Path $library 'snapshot-test.txt'
Set-Content $marker 'keep'
$installer = (Get-Item out/release/*-Setup.exe).FullName
Invoke-Setup $installer '/LANG=zh'
$installed = Join-Path $program 'SaveGit.exe'
if ((Get-FileHash $installed).Hash -ne (Get-FileHash out/SaveGit.exe).Hash) { throw 'Installed file mismatch' }
if (!(Test-Path $shortcut)) { throw 'Missing Start menu link' }
$uninstaller = (Get-Item "$program/unins*.exe").FullName
Invoke-Setup $uninstaller ''
if ((Test-Path $installed) -or (Test-Path $shortcut)) { throw 'Uninstall left program files or shortcut' }
if ((Get-Content $marker -Raw).Trim() -ne 'keep') { throw 'Uninstall changed the library' }
Write-Host 'Install, EXE hash, Start menu link, uninstall and library preservation passed.'
