<#
.SYNOPSIS
Installs, updates and removes the app, and tries what an update must never do.

.DESCRIPTION
Only for a machine that is thrown away afterwards. The parts build on each other in this order. Each one takes about a
minute, and the first one some more:

  Build    makes two versions that differ in little more than their number
  Install  installs the older one, and opens it for the first time
  Refuse   offers it updates that somebody has tampered with
  Fail     updates it while a file is in use, and while the app does not answer
  Update   updates it while it is open
  Remove   removes it, first without and then with the settings
  Look     installs it as people do, and takes pictures of that

There is a line for everything that was checked. If one of them begins with FAILED, the program ends with an error.

.EXAMPLE
Test-Setup.ps1 -Part Build -Studio out\studio -Licenses out\Licenses.txt
Test-Setup.ps1 -Part Install, Refuse
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [ValidateSet('Build', 'Install', 'Refuse', 'Fail', 'Update', 'Remove', 'Look')] [string[]] $Part,
    # The programs as they are released.
    [string] $Programs = (Join-Path $PSScriptRoot '..\target\release'),
    # Only for Build, as for Build-Setup.ps1.
    [string] $Studio,
    [string] $Licenses,
    [string] $Compiler,
    [string] $Work
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
# Programs say themselves whether they have worked.
$PSNativeCommandUseErrorActionPreference = $false

if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'this would remove the app of whoever runs it, so it is only for the machines of GitHub'
}
if (-not $Work) { $Work = Join-Path $env:RUNNER_TEMP 'setup' }

$old, $new = '9.1.0', '9.2.0'
$isArm = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64'
$architecture = if ($isArm) { 'arm64' } else { 'x64' }
$setup = "Screenshot-Windows-$architecture.exe"
$fixture = Join-Path $Work 'release-fixture.exe'
$site = Join-Path $Work 'site'

$app = Join-Path $env:LOCALAPPDATA 'Programs\Screenshot'
$settings = Join-Path $env:APPDATA 'Screenshot'
$temporary = Join-Path $env:LOCALAPPDATA 'Screenshot'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Screenshot.lnk'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\io.github.zoefix.screenshot_is1'
$atLogin = 'HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run'
$address = 'HKEY_CURRENT_USER\Software\Classes\screenshot'
# Somebody has put it into the folder of the app, where it has no business to be.
$foreign = "Studio\Somebody's file.txt"

$script:failures = 0
$script:server = $null

function Confirm-That([string] $what, [scriptblock] $test) {
    $reason = ''
    try { $isRight = [bool] (& $test) } catch { $isRight, $reason = $false, " ($_)" }
    if (-not $isRight) { $script:failures++ }
    Write-Host "$(if ($isRight) { 'ok     ' } else { 'FAILED ' })$what$reason"
}

function Wait-For([scriptblock] $test, [int] $seconds = 30) {
    $deadline = [DateTime]::UtcNow.AddSeconds($seconds)
    while (-not (& $test)) {
        if ([DateTime]::UtcNow -gt $deadline) { return $false }
        Start-Sleep -Milliseconds 200
    }
    $true
}

# The app that stays open. Windows has a program with a similar name, so the path decides.
function Get-Resident {
    Get-Process -Name Screenshot -ErrorAction Ignore | Where-Object Path -EQ "$app\Screenshot.exe" | Select-Object -First 1
}

# Like Windows does when somebody signs in, or by hand.
function Open-App([switch] $ByHand) {
    if (Get-Resident) { return }
    $how = if ($ByHand) { @{} } else { @{ ArgumentList = '--at-login' } }
    Start-Process "$app\Screenshot.exe" -WorkingDirectory $app @how
    $isThere = {
        $name = $null
        $isOpen = [Threading.Mutex]::TryOpenExisting('Local\io.github.zoefix.screenshot', [ref] $name)
        if ($name) { $name.Dispose() }
        $isOpen
    }
    if (-not (Wait-For $isThere)) { throw 'the app does not open' }
    # Until it has its icon and its hot keys.
    Start-Sleep 2
}

# Start-Process -Wait would also wait for the app that the setup opens.
function Invoke-Quietly([string] $program, [string] $name, [string[]] $wishes = @()) {
    $wishes = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$(Join-Path $Work "$name.log")`"") + $wishes
    $process = Start-Process $program -ArgumentList $wishes -PassThru
    # PowerShell only remembers how the process has ended if somebody has asked for this before.
    $null = $process.Handle
    if (-not $process.WaitForExit(120000)) { throw "$name does not end" }
    $process.ExitCode
}

function Install-Version([string] $version, [string] $name) {
    Invoke-Quietly (Join-Path $Work "$version\$setup") $name
}

function Uninstall-App([string] $name, [string[]] $wishes = @()) {
    $null = Invoke-Quietly "$app\unins000.exe" $name $wishes
    # A copy of the program does the work, which has to outlive the program for that.
    if (-not (Wait-For { -not (Test-Path $entry) -and -not (Test-Path "$app\unins000.exe") } 60)) { throw "$name does not end" }
    Start-Sleep 1
}

function Invoke-Updater([string] $order, [string] $program = "$app\screenshot-updater.exe") {
    & $program $order | ForEach-Object { $_ | ConvertFrom-Json }
}

function Get-Snapshot {
    Get-ChildItem $app -Recurse -File -Force | Get-FileHash | ForEach-Object { "$($_.Path) $($_.Hash)" }
}

function Test-Installed([string] $version) {
    # The old version goes after the setup has ended.
    $null = Wait-For { -not (Test-Path "$app\Screenshot.old") }
    Confirm-That "all files of $version are there, and no others" {
        $listed = Get-Content "$app\Contents.txt"
        $found = Get-ChildItem $app -Recurse -File -Force |
            ForEach-Object { [IO.Path]::GetRelativePath($app, $_.FullName) } |
            Where-Object { $_ -notmatch '^unins000\.(exe|dat|msg)$' -and $_ -ne $foreign }
        ($listed -contains "Studio\Only in $version.txt") -and -not (Compare-Object $listed $found)
    }
    Confirm-That "the updater is that of $version" {
        (Get-Item "$app\screenshot-updater.exe").VersionInfo.ProductVersion -eq $version
    }
    Confirm-That "Windows has $version in its list of apps" {
        $about = Get-ItemProperty $entry
        $about.DisplayVersion -eq $version -and $about.InstallLocation.TrimEnd('\') -eq $app
    }
}

# What GitHub has to say about a release

function Start-Site {
    New-Item -ItemType Directory -Force $site | Out-Null
    $log = Join-Path $Work 'site.log'
    $script:server = Start-Process $fixture -ArgumentList 'serve', "`"$site`"" -RedirectStandardOutput $log -NoNewWindow -PassThru
    if (-not (Wait-For { (Get-Content $log -TotalCount 1) -like 'http://127.0.0.1:*' })) { throw 'the server does not start' }
    $env:SCREENSHOT_UPDATE_FEED = "$(Get-Content $log -TotalCount 1)/latest.json"
    $env:SCREENSHOT_SETUP_LOG = Join-Path $Work 'update.log'
}

function Stop-Site {
    if ($script:server) {
        $script:server.Kill()
        $script:server.WaitForExit()
    }
    $script:server = $null
}

function Write-Sums([int] $key = 7) {
    $sum = (Get-FileHash "$site\$setup" -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$site\SHA256SUMS.txt", "$sum  $setup`n")
    & $fixture sign "$site\SHA256SUMS.txt" $key
    if ($LASTEXITCODE) { throw 'the checksums were not signed' }
}

function Write-Release([string] $version) {
    $page = 'https://github.com/zoefix/screenshot/releases'
    $files = Get-ChildItem $site -File | Where-Object Name -NotMatch '\.(json|redirect)$'
    @{
        tag_name     = "v$version"
        name         = "Screenshot $version"
        body         = '- Nothing but a test'
        html_url     = "$page/tag/v$version"
        published_at = '2027-01-01T00:00:00Z'
        draft        = $false
        prerelease   = $false
        assets       = @($files | ForEach-Object {
                @{ name = $_.Name; size = $_.Length; browser_download_url = "$page/download/v$version/$($_.Name)" }
            })
    } | ConvertTo-Json -Depth 5 | Set-Content "$site\latest.json"
}

function Edit-Release([scriptblock] $change) {
    $release = Get-Content "$site\latest.json" -Raw | ConvertFrom-Json -AsHashtable
    & $change $release
    $release | ConvertTo-Json -Depth 5 | Set-Content "$site\latest.json"
}

# The installer may be another one than the release says.
function New-Site([string] $installer, [string] $version) {
    Get-ChildItem $site -File | Remove-Item
    Copy-Item (Join-Path $Work "$installer\$setup") $site
    Write-Sums
    Write-Release $version
}

# The parts

function Build-Versions {
    if (Test-Path $Work) { Remove-Item $Work -Recurse -Force }
    New-Item -ItemType Directory $Work | Out-Null
    if (-not $Compiler) { $Compiler = & (Join-Path $PSScriptRoot 'Get-InnoSetup.ps1') -Folder (Join-Path $Work 'InnoSetup') }
    $workspace = Join-Path $PSScriptRoot '..'
    foreach ($version in $old, $new) {
        $env:SCREENSHOT_TEST_VERSION = $version
        cargo build --locked --manifest-path (Join-Path $workspace 'Cargo.toml') --package screenshot-updater --features testing
        if ($LASTEXITCODE) { throw "the updater of $version was not built" }

        $parts = Join-Path $Work "parts-$version"
        New-Item -ItemType Directory $parts | Out-Null
        $names = 'Screenshot.exe', 'screenshot-assistants.exe', 'screenshot-encoder.exe', 'screenshot-reader.exe', 'screenshot-recorder.exe'
        foreach ($name in $names) {
            Copy-Item (Join-Path $Programs $name) $parts
        }
        Copy-Item (Join-Path $Programs 'Models') (Join-Path $parts 'Models') -Recurse
        Copy-Item (Join-Path $workspace 'target\debug\screenshot-updater.exe') $parts
        Copy-Item $Studio (Join-Path $parts 'studio') -Recurse
        Set-Content (Join-Path $parts "studio\Only in $version.txt") $version
        $wishes = @{
            Architecture = $architecture
            Programs     = $parts
            Studio       = Join-Path $parts 'studio'
            Licenses     = $Licenses
            Output       = Join-Path $Work $version
            Version      = $version
            Compiler     = $Compiler
        }
        & (Join-Path $PSScriptRoot 'Build-Setup.ps1') @wishes -Quick
        Remove-Item $parts -Recurse -Force
        Confirm-That "there is an installer of $version, which says so" {
            (Get-Item (Join-Path $Work "$version\$setup")).VersionInfo.FileVersion -like "$version*"
        }
    }
    Remove-Item Env:SCREENSHOT_TEST_VERSION
    Copy-Item (Join-Path $workspace 'target\debug\release-fixture.exe') $fixture
}

function Write-Settings {
    # Otherwise a guide opens at the first start, and the app asks GitHub about updates.
    New-Item -ItemType Directory -Force $settings | Out-Null
    Set-Content "$settings\settings.json" '{ "state.onboardingDone": true, "updates.automatic": false }'
}

function Get-Studio {
    Get-Process -Name 'Screenshot Studio' -ErrorAction Ignore |
        Where-Object Path -EQ "$app\Studio\Screenshot Studio.exe" | Select-Object -First 1
}

# What somebody sees who has never had the app.
function Test-FirstStart {
    Open-App
    Confirm-That 'it opens' { Get-Resident }
    Confirm-That 'the guide opens with it' {
        Wait-For { ($guide = Get-Studio) -and $guide.MainWindowHandle -ne [IntPtr]::Zero }
    }
    $null = (Get-Studio).CloseMainWindow()
    Confirm-That '  and ends when somebody closes it' { Wait-For { -not (Get-Studio) } }
    Confirm-That '  and the app stays' { Get-Resident }
    Confirm-That '  and remembers that the guide was there' {
        Wait-For {
            (Test-Path "$settings\settings.json") -and
            (Get-Content "$settings\settings.json" -Raw | ConvertFrom-Json -AsHashtable)['state.onboardingDone']
        }
    }
    Start-Process "$app\Screenshot.exe" '--quit'
    Confirm-That 'it ends when somebody wants it to' { Wait-For { -not (Get-Resident) } }
    Open-App
    Confirm-That 'the guide does not come again' { -not (Get-Studio) }
    Start-Process "$app\Screenshot.exe" '--quit'
    $null = Wait-For { -not (Get-Resident) }
    Open-App -ByHand
    Confirm-That 'it shows its settings to whoever opens it' {
        Wait-For { ($window = Get-Studio) -and $window.MainWindowHandle -ne [IntPtr]::Zero }
    }
    $null = (Get-Studio).CloseMainWindow()
    $null = Wait-For { -not (Get-Studio) }
    # Only Windows itself shows what becomes of an address on the way.
    Start-Process 'screenshot://settings'
    Confirm-That 'it shows them to whoever opens their address' {
        Wait-For { ($window = Get-Studio) -and $window.MainWindowHandle -ne [IntPtr]::Zero }
    }
    Start-Process "$app\Screenshot.exe" '--quit'
    Confirm-That '  and they end with it' { Wait-For { -not (Get-Resident) -and -not (Get-Studio) } }
}

function Test-Install {
    Confirm-That 'the setup succeeds' { (Install-Version $old 'install') -eq 0 }
    Test-Installed $old
    Confirm-That 'nothing opens by itself' { -not (Get-Resident) }
    Confirm-That 'it is in the start menu' { Test-Path $shortcut }
    Confirm-That 'it is not on the desktop' {
        -not (Test-Path (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Screenshot.lnk'))
    }
    Confirm-That 'it does not start with Windows' { $null -eq [Microsoft.Win32.Registry]::GetValue($atLogin, 'Screenshot', $null) }
    Confirm-That 'addresses lead to it, and bring nothing but one argument' {
        $null -ne [Microsoft.Win32.Registry]::GetValue($address, 'URL Protocol', $null) -and
            [Microsoft.Win32.Registry]::GetValue("$address\shell\open\command", '', $null) -eq "`"$app\Screenshot.exe`" --address `"%1`""
    }
    Test-FirstStart
    Write-Settings
}

function Test-Refusal([string] $what, [string] $problem, [scriptblock] $change) {
    & $change
    $states = @(Invoke-Updater 'install')
    Confirm-That "refuses $what" {
        if ($states[-1].state -ne 'failed') { throw "it is $($states[-1].state)" }
        if ($states[-1].problem -ne "update.failed.$problem") { throw "it says $($states[-1].problem)" }
        $true
    }
    Confirm-That '  and keeps nothing of it' { -not (Get-ChildItem "$temporary\Update" -ErrorAction Ignore) }
}

function Test-Refuse {
    Open-App
    Start-Site
    $before, $files = (Get-Resident), (Get-Snapshot)

    Test-Refusal 'checksums that somebody has changed' 'signature' {
        New-Site $new $new
        $sums = [IO.File]::ReadAllText("$site\SHA256SUMS.txt")
        $first = if ($sums[0] -eq '0') { '1' } else { '0' }
        [IO.File]::WriteAllText("$site\SHA256SUMS.txt", $first + $sums.Substring(1))
    }
    Test-Refusal 'checksums that somebody else has signed' 'signature' { Write-Sums 8 }
    Test-Refusal 'an installer with a single other bit' 'checksum' {
        Write-Sums
        $file = [IO.File]::Open("$site\$setup", 'Open', 'ReadWrite')
        $file.Position = $file.Length / 2
        $byte = $file.ReadByte()
        $file.Position--
        $file.WriteByte($byte -bxor 1)
        $file.Dispose()
    }
    Test-Refusal 'an installer that is larger than announced' 'download' {
        New-Site $new $new
        Edit-Release { param($release) ($release.assets | Where-Object { $_.name -eq $setup }).size -= 1 }
    }
    Test-Refusal 'an installer that ends early' 'download' {
        Edit-Release { param($release) ($release.assets | Where-Object { $_.name -eq $setup }).size += 2 }
    }
    Test-Refusal 'an installer from somewhere else' 'download' {
        Write-Release $new
        Set-Content "$site\$setup.redirect" 'https://example.com/setup.exe'
    }
    Test-Refusal 'a release with an address somewhere else' 'server' {
        Remove-Item "$site\$setup.redirect"
        Edit-Release { param($release) $release.assets[0].browser_download_url = 'https://example.com/setup.exe' }
    }
    Test-Refusal 'a release that is not for everybody yet' 'server' {
        Write-Release $new
        Edit-Release { param($release) $release.prerelease = $true }
    }
    Test-Refusal 'a release that nobody has signed' 'server' {
        Remove-Item "$site\SHA256SUMS.txt.sig"
        Write-Release $new
    }
    Confirm-That '  and does not offer it either' { (Invoke-Updater 'check').state -eq 'current' }
    # Its signature is good, because it was once a release.
    Test-Refusal 'an old installer under a new number' 'version' { New-Site $old '9.3.0' }
    Test-Refusal 'an older release' 'version' { Write-Release '9.0.0' }
    Confirm-That '  and does not offer it either' { (Invoke-Updater 'check').state -eq 'current' }
    Test-Refusal 'the same release once more' 'version' { Write-Release $old }

    New-Site $new $new
    Confirm-That 'offers a release that is newer' {
        $state = Invoke-Updater 'check'
        $state.state -eq 'available' -and $state.news.version -eq $new
    }
    Confirm-That 'updates only what was installed' {
        Copy-Item "$app\screenshot-updater.exe" "$Work\copy.exe"
        (Invoke-Updater 'install' "$Work\copy.exe").problem -eq 'update.failed.notWritable'
    }
    # Nobody has installed that one either, but it only gets as far as noticing this if it has a key.
    $hasKey = (Get-Content (Join-Path $PSScriptRoot '..\updater\release-key.txt') -Raw).Trim() -match '^[0-9a-f]{64}$'
    $problem = if ($hasKey) { 'update.failed.notWritable' } else { 'update.failed.signature' }
    Confirm-That "the updater of the release says $problem" {
        (Invoke-Updater 'install' (Join-Path $Programs 'screenshot-updater.exe')).problem -eq $problem
    }

    Confirm-That 'the app has stayed open all the time' { (Get-Resident).Id -eq $before.Id }
    Confirm-That 'none of its files has changed' { -not (Compare-Object $files (Get-Snapshot)) }
}

function Test-Fail {
    Add-Type -Namespace Native -Name Process -MemberDefinition @'
[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);
[DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr process);
'@
    Open-App
    Start-Site
    New-Site $new $new
    $before, $files = (Get-Resident), (Get-Snapshot)

    $null = [Native.Process]::NtSuspendProcess($before.Handle)
    try { $states = @(Invoke-Updater 'install') } finally { $null = [Native.Process]::NtResumeProcess($before.Handle) }
    Confirm-That 'says so when the app does not answer' {
        $states[-1].state -eq 'failed' -and $states[-1].problem -eq 'update.failed.unknown'
    }
    Start-Sleep 3
    Confirm-That '  and the app goes on as soon as it can' { (Get-Resident).Id -eq $before.Id }
    Confirm-That '  and none of its files has changed' { -not (Compare-Object $files (Get-Snapshot)) }

    # Nobody can move the folder that it is in.
    $lock = [IO.File]::Open("$app\Studio\Screenshot Studio.exe", 'Open', 'Read', 'Read')
    try {
        $null = Invoke-Updater 'install'
        Confirm-That 'opens the app again when a file is in use' {
            Wait-For { ($now = Get-Resident) -and $now.Id -ne $before.Id } 90
        }
        Confirm-That '  and the setup says so, too' { Select-String -Quiet 'restore: 0' $env:SCREENSHOT_SETUP_LOG }
        Confirm-That '  and all files are as they were' { -not (Compare-Object $files (Get-Snapshot)) }
        Confirm-That '  and the download is gone' { Wait-For { -not (Test-Path "$temporary\Update") } 90 }
    } finally {
        $lock.Dispose()
    }
    Test-Installed $old
}

function Test-Update {
    Open-App
    Start-Site
    New-Site $new $new
    $before = Get-Resident
    Set-Content (Join-Path $app $foreign) 'mine'

    $states = @(Invoke-Updater 'install')
    Confirm-That 'tells how much has arrived' {
        $loading = @($states | Where-Object state -EQ 'loading')
        $loading[0].share -eq 0 -and $loading[-1].share -eq 1 -and $states[-1].state -eq 'installing'
    }
    Confirm-That 'the new version opens' { Wait-For { ($now = Get-Resident) -and $now.Id -ne $before.Id } 90 }
    Confirm-That '  and knows that it is new' {
        (Get-CimInstance Win32_Process -Filter "ProcessId = $((Get-Resident).Id)").CommandLine -like '*--updated*'
    }
    Confirm-That 'nothing is left of the update' {
        $rest = "$app\Screenshot.new", "$app\Screenshot.old", "$temporary\Update"
        Wait-For { (Test-Path $rest) -notcontains $true } 90
    }
    Test-Installed $new
    Confirm-That 'what somebody has put there has stayed' { (Get-Content (Join-Path $app $foreign)) -eq 'mine' }
    Confirm-That 'the settings are the same' {
        $now = Get-Content "$settings\settings.json" -Raw | ConvertFrom-Json -AsHashtable
        $now['state.onboardingDone'] -eq $true -and $now['updates.automatic'] -eq $false
    }
    Confirm-That 'there is nothing newer any more' { (Invoke-Updater 'check').state -eq 'current' }
}

function Test-Remove {
    Open-App
    # As the app does it when somebody wants it to.
    [Microsoft.Win32.Registry]::SetValue($atLogin, 'Screenshot', "`"$app\Screenshot.exe`" --at-login")
    $capture = "$temporary\History\0A1B2C3D-0000-4000-8000-000000000001"
    New-Item -ItemType Directory -Force "$settings\Screenshots", "$settings\Backdrops", "$temporary\Thumbnails", $capture | Out-Null
    $picture = "$settings\Screenshots\Somebody's picture.png"
    Set-Content $picture, "$settings\Backdrops\1.png", "$temporary\Thumbnails\1.png", "$capture\image.png" 'a picture'

    Uninstall-App 'uninstall'
    Confirm-That 'the app was closed' { -not (Get-Resident) }
    Confirm-That 'only what somebody has put there is left in its folder' {
        $left = @(Get-ChildItem $app -Recurse -File -Force)
        $left.Count -eq 1 -and $left[0].FullName -eq (Join-Path $app $foreign)
    }
    Confirm-That 'it is no longer in the start menu' { -not (Test-Path $shortcut) }
    Confirm-That 'it no longer starts with Windows' { $null -eq [Microsoft.Win32.Registry]::GetValue($atLogin, 'Screenshot', $null) }
    Confirm-That 'addresses no longer lead to it' { $null -eq [Microsoft.Win32.Registry]::GetValue($address, '', $null) }
    Confirm-That 'what was only there for a while is gone' { -not (Test-Path "$temporary\Thumbnails") }
    Confirm-That 'the history is still there' { Test-Path "$capture\image.png" }
    Confirm-That 'the settings are still there' {
        (Test-Path "$settings\settings.json") -and (Test-Path "$settings\Backdrops\1.png")
    }
    Confirm-That 'the pictures are still there' { Test-Path $picture }

    Remove-Item $app -Recurse -Force
    Confirm-That 'it can be installed again' { (Install-Version $new 'install-again') -eq 0 }
    Test-Installed $new
    Uninstall-App 'uninstall-all' '/DeleteSettings=1'
    Confirm-That 'its folder is gone' { -not (Test-Path $app) }
    Confirm-That 'the settings are gone, too' {
        -not (Test-Path "$settings\settings.json") -and -not (Test-Path "$settings\Backdrops")
    }
    Confirm-That 'the history is gone, too' { -not (Test-Path $temporary) }
    Confirm-That 'the pictures are still there' { Test-Path $picture }
    Remove-Item $settings -Recurse -Force
}

function Test-Look {
    Add-Type -AssemblyName System.Drawing, System.Windows.Forms
    Add-Type -Namespace Native -Name Window -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Edges { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string kind, string title);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr window, int which, out Edges edges, int size);
'@
    $pictures = Join-Path $Work 'pictures'
    New-Item -ItemType Directory -Force $pictures | Out-Null
    $colors = 'HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Write-Settings

    function Find-Wizard { [Native.Window]::FindWindow('TWizardForm', [NullString]::Value) }
    function Save-Picture([string] $name) {
        $edges = [Native.Window+Edges]::new()
        # Without the shadow around it.
        $null = [Native.Window]::DwmGetWindowAttribute((Find-Wizard), 9, [ref] $edges, 16)
        $picture = [Drawing.Bitmap]::new($edges.Right - $edges.Left, $edges.Bottom - $edges.Top)
        $canvas = [Drawing.Graphics]::FromImage($picture)
        $canvas.CopyFromScreen($edges.Left, $edges.Top, 0, 0, $picture.Size)
        $picture.Save((Join-Path $pictures "$name.png"))
    }
    function Send-Key([string] $key) {
        $null = [Native.Window]::SetForegroundWindow((Find-Wizard))
        Start-Sleep -Milliseconds 300
        [Windows.Forms.SendKeys]::SendWait($key)
    }

    foreach ($language in 'zhHant', 'en', 'zhHans', 'ja') {
        foreach ($look in 'light', 'dark') {
            [Microsoft.Win32.Registry]::SetValue($colors, 'AppsUseLightTheme', [int] ($look -eq 'light'))
            $process = Start-Process (Join-Path $Work "$new\$setup") -ArgumentList "/LANG=$language" -PassThru
            $null = $process.Handle
            Confirm-That "the setup opens, $language, $look" { Wait-For { (Find-Wizard) -ne [IntPtr]::Zero } }
            # The first time it takes a while until everything is drawn.
            Start-Sleep 3
            Save-Picture "$language-$look-1"
            if ($language -ne 'zhHant') {
                Send-Key '{ESC}'
                Confirm-That '  and ends without a question' { $process.WaitForExit(10000) }
                continue
            }
            Send-Key '{ENTER}'
            Start-Sleep -Milliseconds 800
            Save-Picture "$language-$look-2"
            Confirm-That '  and installs the app' { Wait-For { Test-Path $entry } 60 }
            Start-Sleep 3
            Save-Picture "$language-$look-3"
            Send-Key '{ENTER}'
            Confirm-That '  and opens it' { Wait-For { Get-Resident } }
            Confirm-That '  and has ended' { $process.WaitForExit(10000) -and $process.ExitCode -eq 0 }
            Uninstall-App "uninstall-$look" '/DeleteSettings=1'
            Write-Settings
        }
    }
    [Microsoft.Win32.Registry]::SetValue($colors, 'AppsUseLightTheme', 1)
}

try {
    foreach ($name in $Part) {
        Write-Host "`n$name"
        switch ($name) {
            'Build' { Build-Versions }
            'Install' { Test-Install }
            'Refuse' { Test-Refuse }
            'Fail' { Test-Fail }
            'Update' { Test-Update }
            'Remove' { Test-Remove }
            'Look' { Test-Look }
        }
        Stop-Site
    }
} finally {
    Stop-Site
}
if ($script:failures) {
    Write-Host "`n$($script:failures) checks have failed"
    exit 1
}
# Otherwise the updater would decide, which is supposed to refuse most of this.
exit 0
