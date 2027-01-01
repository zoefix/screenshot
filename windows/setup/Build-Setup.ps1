<#
.SYNOPSIS
Makes the installer for one kind of processor.

.EXAMPLE
Build-Setup.ps1 -Architecture x64 -Programs target\release -Studio out\studio -Licenses out\Licenses.txt -Output out
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Architecture,
    # Has the programs that Cargo builds, and the folder Models with what reads text.
    [Parameter(Mandatory)] [string] $Programs,
    # Has Screenshot Studio.exe, and everything that this one needs.
    [Parameter(Mandatory)] [string] $Studio,
    [Parameter(Mandatory)] [string] $Licenses,
    [Parameter(Mandatory)] [string] $Output,
    # Otherwise the one of the app. Only tests have others.
    [string] $Version,
    # ISCC.exe. Otherwise it is downloaded.
    [string] $Compiler,
    # Checks everything that would keep people from ever getting another update.
    [switch] $Release,
    # Takes less time, and more space.
    [switch] $Quick
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
# Programs say themselves whether they have worked.
$PSNativeCommandUseErrorActionPreference = $false

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$machines = @{ x64 = 0x8664; arm64 = 0xAA64 }
$largest = 70MB

if (-not $Version) { $Version = (Get-Content (Join-Path $root 'VERSION') -Raw).Trim() }
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "$Version is no version" }
New-Item -ItemType Directory -Force $Output | Out-Null
$Output = (Resolve-Path $Output).Path
$work = Join-Path $Output "work-$Architecture-$Version"
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
$stage = Join-Path $work 'programs'
$texts = Join-Path $work 'texts'
New-Item -ItemType Directory $stage, $texts | Out-Null

# The kind of processor that a program was made for.
function Get-Machine([string] $file) {
    $bytes = [IO.File]::ReadAllBytes($file)
    [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 0x3C) + 4)
}

$own = 'Screenshot.exe', 'screenshot-assistants.exe', 'screenshot-encoder.exe', 'screenshot-reader.exe', 'screenshot-recorder.exe',
    'screenshot-updater.exe'

function Copy-Programs {
    foreach ($name in $own) { Copy-Item -LiteralPath (Join-Path $Programs $name) $stage }
    Copy-Item -LiteralPath (Join-Path $Programs 'Models') (Join-Path $stage 'Models') -Recurse
    Copy-Item -LiteralPath $Licenses (Join-Path $stage 'Licenses.txt')
    Copy-Item -LiteralPath $Studio (Join-Path $stage 'Studio') -Recurse
    # They only help to find mistakes, and are larger than everything else.
    Get-ChildItem $stage -Recurse -Filter '*.pdb' | Remove-Item

    foreach ($name in $own + 'Studio\Screenshot Studio.exe') {
        $file = Join-Path $stage $name
        if ((Get-Machine $file) -ne $machines[$Architecture]) { throw "$name is not for $Architecture" }
    }
    # An updater of another version would offer the same update for ever, or none. Only in tests the app has another one.
    foreach ($name in @('screenshot-updater.exe') + @(if ($Release) { 'Screenshot.exe' })) {
        $known = (Get-Item -LiteralPath (Join-Path $stage $name)).VersionInfo.ProductVersion
        if ($known -ne $Version) { throw "$name takes itself for version $known" }
    }
}

# The updater and the uninstaller delete what is on this list, and nothing else.
function Write-List {
    $files = @(Get-ChildItem $stage -Recurse -File -Force | ForEach-Object { [IO.Path]::GetRelativePath($stage, $_.FullName) })
    $files = [string[]] ($files + 'Contents.txt')
    [Array]::Sort($files, [StringComparer]::Ordinal)
    [IO.File]::WriteAllText((Join-Path $stage 'Contents.txt'), ($files -join "`n") + "`n")
}

# The texts of the app take the place of those of Inno Setup, wherever people see them without an error.
$messages = [ordered] @{
    'setup.start.title'    = 'WelcomeLabel1'
    'setup.start.body'     = 'WelcomeLabel2'
    'setup.installing'     = 'InstallingLabel'
    'setup.stop'           = 'ExitSetupMessage'
    'setup.done.title'     = 'FinishedHeadingLabel'
    'setup.done.body'      = 'FinishedLabel', 'FinishedLabelNoIcons'
    'setup.remove.confirm' = 'ConfirmUninstall'
    'setup.remove.done'    = 'UninstalledAll'
}
$custom = [ordered] @{
    'setup.windows'                = 'WrongWindows'
    'setup.processor.title'        = 'WrongProcessor'
    'setup.processor.body'         = 'WrongProcessorText'
    'setup.processor.open'         = 'OpenPage'
    'setup.busy'                   = 'Busy'
    'setup.failed'                 = 'Failed'
    'setup.done.open'              = 'OpenApp'
    'setup.remove.busy'            = 'RemoveBusy'
    'setup.remove.settings.title'  = 'Settings'
    'setup.remove.settings.body'   = 'SettingsText'
    'setup.remove.settings.keep'   = 'KeepSettings'
    'setup.remove.settings.delete' = 'DeleteSettings'
}
# What a language shows until somebody has translated the texts.
$substitutes = @{ 'zh-Hans' = 'zh-Hant'; 'ja' = 'en' }
$other = if ($Architecture -eq 'x64') { 'arm64' } else { 'x64' }
$values = @{ 'setup.start.title' = $Version; 'setup.processor.body' = "Screenshot-Windows-$other.exe" }

function Get-Text($all, [string] $key, [string] $language) {
    $text = $all[$key]
    if (-not $text) { throw "there is no text $key" }
    if (-not $text.ContainsKey($language)) {
        if ($Release) { throw "$key has no text for $language" }
        $language = $substitutes[$language]
    }
    $line = $text[$language].Replace('%@', $values[$key]).Replace("`n", '%n')
    if ($line -match '%(?!n)|[\r\n]') { throw "$key has something in it that means something else to Inno Setup" }
    $line
}

function Write-Texts {
    $file = Join-Path $root 'spec\strings\windows\update.json'
    $all = Get-Content -LiteralPath $file -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
    foreach ($language in 'en', 'zh-Hant', 'zh-Hans', 'ja') {
        # These two would explain the buttons.
        $lines = '[Messages]', 'ClickNext=', 'ClickFinish='
        foreach ($key in $messages.Keys) {
            foreach ($name in $messages[$key]) { $lines += "$name=$(Get-Text $all $key $language)" }
        }
        $lines += '', '[CustomMessages]'
        foreach ($key in $custom.Keys) { $lines += "$($custom[$key])=$(Get-Text $all $key $language)" }
        [IO.File]::WriteAllText((Join-Path $texts "$language.isl"), ($lines -join "`r`n") + "`r`n")
    }
}

# Nobody who has installed a wrong one could ever update again.
function Test-Updater {
    $updater = Join-Path $stage 'screenshot-updater.exe'
    $text = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($updater))
    if ($text.Contains('SCREENSHOT_UPDATE_FEED')) { throw 'this updater is one of the tests' }
    # It says that nobody has installed it here, but only if it has a key.
    $answer = & $updater install | Out-String
    if ($answer -notmatch 'update\.failed\.notWritable') { throw "the updater has no key: $answer" }
}

Copy-Programs
Write-List
Write-Texts
if ($Release) { Test-Updater }

if (-not $Compiler) { $Compiler = & (Join-Path $PSScriptRoot 'Get-InnoSetup.ps1') -Folder (Join-Path $Output 'InnoSetup') }
$wishes = @(
    '--quiet'
    "--output-dir=$Output"
    "--define=Version=$Version"
    "--define=Architecture=$Architecture"
    "--define=Programs=$stage"
    "--define=Texts=$texts"
)
if ($Quick) { $wishes += '--define=Quick=1' }
& $Compiler @wishes (Join-Path $PSScriptRoot 'Setup.iss')
if ($LASTEXITCODE) { throw "Inno Setup did not make the installer: $LASTEXITCODE" }

$setup = Get-Item -LiteralPath (Join-Path $Output "Screenshot-Windows-$Architecture.exe")
if ($Release -and $setup.Length -gt $largest) { throw "the installer has $($setup.Length) bytes, which is too much" }
Remove-Item -LiteralPath $work -Recurse -Force
Write-Host ('{0}  {1:N1} MB' -f $setup.Name, ($setup.Length / 1MB))
