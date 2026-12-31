<#
.SYNOPSIS
Puts one certain version of Inno Setup into a folder, and says where its compiler is.

.DESCRIPTION
The machines of GitHub have an older one, which changes whenever they do. This one stays in its folder and leaves no
traces in Windows. It is from 2026-10-28: https://github.com/jrsoftware/issrc/releases/tag/is-7_1_1
#>
[CmdletBinding()]
param([Parameter(Mandatory)] [string] $Folder)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

$address = 'https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/innosetup-7.1.1-x64.exe'
$sum = '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0'

$Folder = (New-Item -ItemType Directory -Force $Folder).FullName
$compiler = Join-Path $Folder 'ISCC.exe'
if (-not (Test-Path -LiteralPath $compiler)) {
    $installer = Join-Path $Folder 'innosetup.exe'
    Invoke-WebRequest $address -OutFile $installer
    if ((Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ne $sum) {
        Remove-Item -LiteralPath $installer
        throw "wrong checksum of $address"
    }
    $wishes = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/PORTABLE=1', "/DIR=`"$Folder`""
    $process = Start-Process $installer -ArgumentList $wishes -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "Inno Setup was not installed: $($process.ExitCode)" }
    Remove-Item -LiteralPath $installer
}
$compiler
