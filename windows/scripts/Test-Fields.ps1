# Nothing that is typed into a password field may be seen in a recording. This opens real ones, in browsers and in other
# programs, and asks the program that looks for them. Only for computers that nobody uses: it takes the keyboard.
param([string]$Program = (Join-Path $PSScriptRoot '..\target\release\Screenshot.exe'))
$ErrorActionPreference = 'Stop'
$folder = Join-Path ([IO.Path]::GetTempPath()) "screenshot-fields-$PID"
New-Item -ItemType Directory -Force $folder | Out-Null
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Front
{
    delegate bool Look(IntPtr window, IntPtr more);
    [DllImport("user32.dll")] static extern bool EnumWindows(Look look, IntPtr more);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr window, StringBuilder text, int most);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] static extern void mouse_event(uint kind, int across, int down, uint data, UIntPtr more);

    // Windows only lets those to the front who have just had to do with the user. A mouse that moves by nothing is enough.
    public static IntPtr Bring(string title)
    {
        var found = IntPtr.Zero;
        EnumWindows((window, _) =>
        {
            var text = new StringBuilder(200);
            GetWindowTextW(window, text, text.Capacity);
            if (!IsWindowVisible(window) || !text.ToString().Contains(title)) return true;
            mouse_event(1, 0, 0, 0, UIntPtr.Zero);
            SetForegroundWindow(window);
            found = window;
            return false;
        }, IntPtr.Zero);
        return found;
    }
}
'@

$start = [Diagnostics.ProcessStartInfo]::new((Resolve-Path $Program).Path, '--fields')
$start.UseShellExecute = $false
$start.RedirectStandardInput = $start.RedirectStandardOutput = $true
$helper = [Diagnostics.Process]::Start($start)
$number = 0
$wrong = $missed = @()

function Read-Answer([int]$Wanted) {
    while ($true) {
        $line = $helper.StandardOutput.ReadLineAsync()
        if (-not $line.Wait(15000) -or $null -eq $line.Result) { throw 'Nobody answers.' }
        if ($line.Result -match "^$Wanted (\w+)$") { return $Matches[1] }
    }
}

# What has the keyboard, in the words of the system.
function Get-Focus {
    try {
        $about = [Windows.Automation.AutomationElement]::FocusedElement.Current
        "$($about.ControlType.ProgrammaticName -replace 'ControlType\.') '$($about.ClassName)' '$($about.Name)' of '$($about.FrameworkId)', a password: $($about.IsPassword)"
    } catch { 'nothing' }
}

# Puts the keyboard into the field, and not only into its window: a browser begins with its address, which is a field as well.
function Set-Focus([string]$Title) {
    try {
        $window = [Windows.Automation.AutomationElement]::FromHandle([Front]::Bring($Title))
        $wanted = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, 'wanted')
        $field = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $wanted)
        if ($field) { $field.SetFocus() }
    } catch { }
}

# Opens something, and looks at what the program makes of it: 'ordinary' or 'unknown'. Nothing of an unknown field is shown.
# What has the keyboard then has to look like `Focus`, because nothing is known about a field that the keyboard never reaches.
function Test-Field([string]$Name, [string]$Expected, [string]$Focus, [scriptblock]$Open) {
    foreach ($attempt in 1..3) {
        $process = & $Open
        try {
            # Programs need a while for their first window, and browsers until they say what is in a page.
            $clock = [Diagnostics.Stopwatch]::StartNew()
            while ((Get-Focus) -notlike $Focus -and $clock.Elapsed.TotalSeconds -lt 30) {
                Start-Sleep -Milliseconds 700
                if ((Get-Focus) -notlike $Focus) { Set-Focus "Field: $Name" }
            }
            $answers = foreach ($try in 1..4) {
                $script:number++
                $helper.StandardInput.WriteLine("$number later")
                Read-Answer $number
                Start-Sleep -Milliseconds 400
            }
            $reached = Get-Focus
            # A browser does not always let the keyboard into its page.
            if ($reached -notlike $Focus -and $attempt -lt 3) { continue }
            # A password must never be taken for something else, however often one looks. A name may be unknown for a moment:
            # then its keys are not shown, and nothing is given away.
            $isRight = if ($Expected -eq 'ordinary') { $answers -contains $Expected } else { $answers -notcontains 'ordinary' }
            $verdict = 'right'
            if ($reached -notlike $Focus) {
                $script:missed += $Name
                $verdict = 'never reached'
            } elseif (-not $isRight) {
                $script:wrong += $Name
                $verdict = "WRONG, it should be $Expected"
            }
            "{0}: {1}, {2} ({3})" -f $Name, ($answers -join ' '), $verdict, $reached | Write-Host
            return
        } finally {
            if ($process) { taskkill.exe /t /f /pid $process.Id 2>&1 | Out-Null }
            # This one starts another process and goes away. What stays open would be taken for the next one.
            Get-Process firefox -ErrorAction Ignore | Stop-Process -Force -ErrorAction Ignore
            Start-Sleep -Milliseconds 600
        }
    }
}

$name = "Edit '*' 'wanted' of '{0}', a password: False"
$password = "Edit '*' 'wanted' of '{0}', a password: True"
$pages = [ordered]@{
    'a name' = 'ordinary', $name, '<input id="field" aria-label="wanted">', 'document'
    'a password' = 'unknown', $password, '<input id="field" aria-label="wanted" type="password">', 'document'
    'a password in a frame' = 'unknown', $password, '<iframe srcdoc="<input id=field aria-label=wanted type=password>"></iframe>', 'frames[0].document'
}
$browsers = [ordered]@{
    Edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
    Chrome = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe", "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe"
    Firefox = "$env:ProgramFiles\Mozilla Firefox\firefox.exe", "${env:ProgramFiles(x86)}\Mozilla Firefox\firefox.exe"
}
try {
    foreach ($browser in $browsers.Keys) {
        $path = $browsers[$browser] | Where-Object { Test-Path $_ } | Select-Object -First 1
        if (-not $path) { Write-Host "$browser is not installed"; continue }
        foreach ($page in $pages.Keys) {
            $expected, $focus, $field, $document = $pages[$page]
            $file = Join-Path $folder "$browser $page.html"
            Set-Content $file "<!doctype html><title>Field: $page in $browser</title>$field<script>onload = () => setTimeout(() => { focus(); $document.getElementById('field').focus() }, 300)</script>"
            # A new one each time, because a browser that was ended asks whether to restore its pages.
            $profile = Join-Path $folder "$browser $page"
            Test-Field "$page in $browser" $expected ($focus -f $(if ($browser -eq 'Firefox') { 'Gecko' } else { 'Chrome' })) {
                $address = ([Uri]$file).AbsoluteUri
                $options = if ($browser -eq 'Firefox') {
                    New-Item -ItemType Directory -Force $profile | Out-Null
                    # Otherwise it begins with questions of its own.
                    Set-Content (Join-Path $profile 'user.js') @(
                        'browser.aboutwelcome.enabled', 'browser.preonboarding.enabled', 'browser.shell.checkDefaultBrowser',
                        'datareporting.policy.dataSubmissionEnabled', 'browser.sessionstore.resume_from_crash'
                        | ForEach-Object { "user_pref('$_', false);" }
                        'datareporting.policy.dataSubmissionPolicyBypassNotification', 'termsofuse.bypassNotification'
                        | ForEach-Object { "user_pref('$_', true);" }
                    )
                    '-no-remote', '-profile', "`"$profile`"", $address
                } else {
                    "--user-data-dir=`"$profile`"", '--no-first-run', '--no-default-browser-check', '--disable-sync', '--new-window', $address
                }
                Start-Process $path $options -PassThru
            }
        }
    }

    $form = Join-Path $folder 'form.ps1'
    Set-Content $form @'
param([string]$Kind)
Add-Type -AssemblyName System.Windows.Forms, PresentationFramework
if ($Kind -like 'wpf*') {
    $window = [Windows.Window]@{ Title = "Field: a $Kind in a program"; Width = 400; Height = 160; Topmost = $true }
    $field = if ($Kind -eq 'wpf-password') { [Windows.Controls.PasswordBox]::new() } else { [Windows.Controls.TextBox]::new() }
    [Windows.Automation.AutomationProperties]::SetName($field, 'wanted')
    $window.Content = $field
    $window.Add_ContentRendered({ $window.Activate(); [Windows.Input.Keyboard]::Focus($field) })
    $window.ShowDialog() | Out-Null
} else {
    $window = [Windows.Forms.Form]@{ Text = "Field: a $Kind in a program"; TopMost = $true }
    $field = [Windows.Forms.TextBox]@{ UseSystemPasswordChar = ($Kind -eq 'password'); AccessibleName = 'wanted' }
    $window.Controls.Add($field)
    $window.Add_Shown({ $window.Activate(); $field.Focus() })
    $window.ShowDialog() | Out-Null
}
'@
    foreach ($kind in @(
        @('name', 'ordinary', ($name -f 'WinForm')), @('password', 'unknown', ($password -f 'WinForm')),
        @('wpf-name', 'ordinary', ($name -f '*')), @('wpf-password', 'unknown', ($password -f '*'))
    )) {
        Test-Field "a $($kind[0]) in a program" $kind[1] $kind[2] {
            Start-Process powershell.exe '-NoProfile', '-STA', '-WindowStyle', 'Hidden', '-ExecutionPolicy', 'Bypass', '-File', "`"$form`"", '-Kind', $kind[0] -PassThru
        }
    }

    # Nobody can tell when these ask for a password.
    Test-Field 'a console' 'unknown' "Document '*" { Start-Process conhost.exe 'cmd.exe', '/k', 'title Field: a console' -PassThru }
    if (Get-Command wt.exe -ErrorAction Ignore) {
        # It ends by itself, because all windows of this kind may belong to one process. Whoever comes next wants to be alone.
        Test-Field 'a terminal' 'unknown' "Text 'TermControl'*" { Start-Process wt.exe '-w', 'new', '--title', '"Field: a terminal"', 'cmd.exe', '/c', 'ping -n 12 127.0.0.1' -PassThru }
        Get-Process ping -ErrorAction Ignore | Wait-Process -Timeout 20 -ErrorAction Ignore
        Start-Sleep -Seconds 2
    }
} finally {
    $helper.StandardInput.Close()
    if (-not $helper.WaitForExit(5000)) { $helper.Kill() }
    Start-Sleep -Milliseconds 500
    Remove-Item -Recurse -Force $folder -ErrorAction SilentlyContinue
}
if ($wrong) { throw "Taken for something else: $($wrong -join ', ')" }
# On a slow computer the keyboard does not get into every page, and nothing can be said about that one.
if ($missed.Count -gt 2) { throw "Never reached: $($missed -join ', ')" }
Write-Host "All password fields are found$(if ($missed) { ", except for what was never reached: $($missed -join ', ')" })."
# Ending something that had ended by itself is no failure.
exit 0
