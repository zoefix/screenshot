; The installer, for Inno Setup 7. Build-Setup.ps1 gathers everything that it needs, and tells it
;
;   Version       of the app
;   Architecture  x64 or arm64
;   Programs      the folder with all files that are installed, and their list
;   Texts         the folder with the texts for each language
;
; The new version is unpacked into a folder of its own. When it is complete, screenshot-updater.exe closes the app and
; exchanges both versions, which only takes a moment. If anything goes wrong, before or after that, the old one comes
; back.

#define Page "https://github.com/zoefix/screenshot"
#define Program "Screenshot.exe"
#define Updater "screenshot-updater.exe"
#define List "Contents.txt"
; The name that the program that stays open has for itself.
#define Name "io.github.zoefix.screenshot"
#if Architecture == "arm64"
  #define IsWrongProcessor "not IsArm64"
#else
  #define IsWrongProcessor "IsArm64"
#endif

[Setup]
; The updater looks for this name, too.
AppId={#Name}
AppName=Screenshot
AppVersion={#Version}
AppPublisher=zoefix
AppPublisherURL={#Page}
AppSupportURL={#Page}/issues
AppUpdatesURL={#Page}/releases
UninstallDisplayName=Screenshot
UninstallDisplayIcon={app}\{#Program}
; The updater believes only this version, and not the name of the release.
VersionInfoVersion={#Version}
VersionInfoCopyright=MIT License
OutputBaseFilename=Screenshot-Windows-{#Architecture}

; For this user alone, so nobody needs an administrator.
PrivilegesRequired=lowest
DefaultDirName={userpf}\Screenshot
; This one runs on every Windows, and can say why the app does not.
SetupArchitecture=x86
ArchitecturesInstallIn64BitMode=win64
SetupMutex=Local\{#Name}.setup
; The updater does that.
CloseApplications=no
; The app is started from here, would inherit it, and could no longer open everything that its user can.
RedirectionGuard=no

; There is nothing to choose.
DisableWelcomePage=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ShowLanguageDialog=no
UsePreviousLanguage=no

WizardStyle=modern dynamic hidebevels
SetupIconFile=..\screenshot\resources\Screenshot.ico
WizardImageFile=pictures\Large-*.png
WizardImageFileDynamicDark=pictures\Large-*.png
WizardImageBackColor=none
WizardImageBackColorDynamicDark=none
WizardSmallImageFile=pictures\Small-*.png
WizardSmallImageFileDynamicDark=pictures\Small-*.png
WizardSmallImageBackColor=none
WizardSmallImageBackColorDynamicDark=none

#ifdef Quick
Compression=lzma2/fast
#else
Compression=lzma2/ultra64
#endif
SolidCompression=yes
LZMAUseSeparateProcess=yes

[Languages]
; The first one is for everybody whose language is not there.
Name: "en"; MessagesFile: "compiler:Default.isl,{#Texts}\en.isl"
Name: "zhHant"; MessagesFile: "compiler:Languages\ChineseTraditional.isl,{#Texts}\zh-Hant.isl"
Name: "zhHans"; MessagesFile: "compiler:Languages\ChineseSimplified.isl,{#Texts}\zh-Hans.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl,{#Texts}\ja.isl"

[Files]
; The first one, because it is needed before anything else is unpacked.
Source: "{#Programs}\{#Updater}"; Flags: dontcopy
; The uninstaller goes by the list, and not by what this setup has copied.
Source: "{#Programs}\*"; Excludes: "\{#List}"; DestDir: "{app}\Screenshot.new"; Flags: ignoreversion recursesubdirs uninsneveruninstall
Source: "{#Programs}\{#List}"; DestDir: "{app}\Screenshot.new"; Flags: ignoreversion uninsneveruninstall; AfterInstall: ExchangeVersions
; Is there already. Only the question where it belongs can stop the setup.
Source: "{#Programs}\{#List}"; DestDir: "{code:AppUnlessFailed}"; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{autoprograms}\Screenshot"; Filename: "{app}\{#Program}"; WorkingDir: "{app}"; AppUserModelID: "{#Name}"

[Registry]
; Addresses for scripts and other programs. windows/screenshot/src/address.rs knows the few that do anything.
Root: HKCU; Subkey: "Software\Classes\screenshot"; ValueType: string; ValueData: "URL:Screenshot"
Root: HKCU; Subkey: "Software\Classes\screenshot"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\screenshot\DefaultIcon"; ValueType: string; ValueData: """{app}\{#Program}"",0"
Root: HKCU; Subkey: "Software\Classes\screenshot\shell\open\command"; ValueType: string; ValueData: """{app}\{#Program}"" --address ""%1"""

[Run]
Filename: "{app}\{#Program}"; Parameters: "{code:Greeting}"; WorkingDir: "{app}"; Description: "{cm:OpenApp}"; Flags: nowait postinstall skipifsilent

[Code]
const
  // The answers of the updater, as in windows/updater/src/setup.rs.
  Done = 0;
  Failed = 1;
  Busy = 3;
  WasOpen = 10;

  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  // Where Windows remembers that somebody has turned it off in the Task Manager.
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  AddressKey = 'Software\Classes\screenshot';

var
  App, Helper: String;
  HasFailed, IsComplete, MustOpen, DeletesSettings: Boolean;

// Lets the updater do something with the folder of the app. The log gets to know what it says about it.
function Ask(const Order: String): Integer;
var
  Answer: Integer;
begin
  Result := Failed;
  try
    if ExecAndLogOutput(Helper, Order + ' "' + App + '"', '', SW_HIDE, ewWaitUntilTerminated, Answer, nil) then
      Result := Answer;
  except
    Log(GetExceptionMessage);
  end;
  Log(Format('%s: %d', [Order, Result]));
  if Result >= WasOpen then
  begin
    MustOpen := True;
    Result := Result - WasOpen;
  end;
end;

// Starts a program of the app, and does not wait for it.
procedure Start(const Name, Argument: String);
var
  Answer: Integer;
begin
  if not Exec(App + '\' + Name, Argument, App, SW_SHOWNORMAL, ewNoWait, Answer) then
    Log(Format('%s: %s', [Name, SysErrorMessage(Answer)]));
end;

// Setup

function InitializeSetup: Boolean;
var
  Answer: Integer;
begin
  Result := False;
  // Windows 10 22H2
  if not IsWin64 or (GetWindowsVersion < $0A004A65) then
    SuppressibleMsgBox(CustomMessage('WrongWindows'), mbCriticalError, MB_OK, IDOK)
  else if {#IsWrongProcessor} then
  begin
    Answer := SuppressibleTaskDialogMsgBox(CustomMessage('WrongProcessor'), CustomMessage('WrongProcessorText'),
      mbError, MB_OKCANCEL, [CustomMessage('OpenPage')], 0, IDCANCEL);
    if Answer = IDOK then
      ShellExec('', '{#Page}/releases/latest', '', '', SW_SHOWNORMAL, ewNoWait, Answer);
  end
  else
    Result := True;
end;

procedure InitializeWizard;
begin
  // The names of all the files that go by help nobody.
  WizardForm.FilenameLabel.Visible := False;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpWelcome then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  // As long as nothing has happened, there is nothing to ask.
  Confirm := CurPageID = wpInstalling;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  App := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  Helper := ExpandConstant('{tmp}\{#Updater}');
  Result := CustomMessage('Failed');
  try
    ExtractTemporaryFile('{#Updater}');
    case Ask('prepare') of
      Done: Result := '';
      Busy: Result := CustomMessage('Busy');
    end;
  except
    Log(GetExceptionMessage);
  end;
end;

procedure ExchangeVersions;
var
  Answer: Integer;
  MayTryAgain: Boolean;
begin
  repeat
    MayTryAgain := False;
    Answer := Ask('replace');
    if Answer = Busy then
      MayTryAgain := SuppressibleMsgBox(CustomMessage('Busy'), mbError, MB_RETRYCANCEL, IDCANCEL) = IDRETRY
    else if Answer <> Done then
      SuppressibleMsgBox(CustomMessage('Failed'), mbCriticalError, MB_OK, IDOK);
  until not MayTryAgain;
  HasFailed := Answer <> Done;
end;

// Setup goes on after every error of a procedure like the one above, but not after one in the answer to where a file
// belongs. It may ask that long before anything is installed, too.
function AppUnlessFailed(Param: String): String;
begin
  if HasFailed then
    Abort;
  Result := ExpandConstant('{app}');
end;

function Greeting(Param: String): String;
begin
  if MustOpen then
    Result := '--updated';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    Exit;
  IsComplete := True;
  // Deletes the old version now, and what was downloaded as soon as this setup has ended.
  Start('{#Updater}', 'tidy');
  if WizardSilent and MustOpen then
    Start('{#Program}', '--updated');
end;

// Also comes when somebody has changed their mind, and when Setup had an error of its own.
procedure DeinitializeSetup;
begin
  if (App = '') or IsComplete then
    Exit;
  Ask('restore');
  if FileExists(App + '\{#Updater}') then
    Start('{#Updater}', 'tidy');
  if MustOpen and WizardSilent then
    // Nobody has seen yet that it did not work.
    Start('{#Program}', '--update-failed')
  else if MustOpen then
    Start('{#Program}', '');
end;

// Uninstall

function IsClosed: Boolean;
var
  Answer: Integer;
begin
  Answer := Ask('close');
  Result := Answer <> Busy;
  // Without the updater nobody can close it, but whoever wants the app to go has to get rid of it even then.
  if (Answer <> Done) and Result then
    Result := not CheckForMutexes('Local\{#Name}');
end;

procedure AskAboutSettings;
begin
  if UninstallSilent then
    DeletesSettings := ExpandConstant('{param:DeleteSettings|0}') = '1'
  else if FileExists(ExpandConstant('{userappdata}\Screenshot\settings.json')) or
    DirExists(ExpandConstant('{localappdata}\Screenshot\History')) then
    // No line may begin with a bracket, which would begin a section.
    case TaskDialogMsgBox(CustomMessage('Settings'), CustomMessage('SettingsText'), mbConfirmation,
      MB_YESNOCANCEL, [CustomMessage('KeepSettings'), CustomMessage('DeleteSettings')], 0) of
      IDYES: DeletesSettings := False;
      IDNO: DeletesSettings := True;
    else
      Abort;
    end;
end;

// A virus scanner may look at a file for a moment.
procedure DeleteSoon(const Name: String);
var
  Tries: Integer;
begin
  Tries := 0;
  while FileExists(Name) and not DeleteFile(Name) and (Tries < 20) do
  begin
    Tries := Tries + 1;
    Sleep(100);
  end;
end;

// Deletes the files of a version, and the folders that are empty without them. Everything else belongs to somebody.
procedure RemoveVersion(const Folder: String);
var
  Files: TArrayOfString;
  Parent: String;
  Index: Integer;
begin
  if not LoadStringsFromFile(Folder + '\{#List}', Files) then
    Exit;
  for Index := 0 to GetArrayLength(Files) - 1 do
    if (Files[Index] <> '') and (Pos(':', Files[Index]) = 0) and (Pos('..', Files[Index]) = 0) then
    begin
      DeleteSoon(Folder + '\' + Files[Index]);
      Parent := ExtractFileDir(Folder + '\' + Files[Index]);
      while (Length(Parent) > Length(Folder)) and RemoveDir(Parent) do
        Parent := ExtractFileDir(Parent);
    end;
end;

procedure RemoveTraces;
var
  Command, Folder: String;
begin
  // Another copy of the app may want to go on starting with Windows.
  if RegQueryStringValue(HKEY_CURRENT_USER, RunKey, 'Screenshot', Command) and
    (Pos(LowerCase(App + '\'), LowerCase(Command)) > 0) then
  begin
    RegDeleteValue(HKEY_CURRENT_USER, RunKey, 'Screenshot');
    RegDeleteValue(HKEY_CURRENT_USER, ApprovedKey, 'Screenshot');
  end;
  if RegQueryStringValue(HKEY_CURRENT_USER, AddressKey + '\shell\open\command', '', Command) and
    (Pos(LowerCase(App + '\'), LowerCase(Command)) > 0) then
    RegDeleteKeyIncludingSubkeys(HKEY_CURRENT_USER, AddressKey);
  // Only the history is meant to last.
  Folder := ExpandConstant('{localappdata}\Screenshot');
  DelTree(Folder + '\Thumbnails', True, True, True);
  DelTree(Folder + '\Update', True, True, True);
  RemoveDir(Folder);
end;

procedure RemoveSettings;
var
  Folder: String;
begin
  Folder := ExpandConstant('{userappdata}\Screenshot');
  DelTree(Folder + '\settings*.json', False, True, False);
  DelTree(Folder + '\Backdrops', True, True, True);
  // Only goes when nothing else is left, such as screenshots.
  RemoveDir(Folder);
  Folder := ExpandConstant('{localappdata}\Screenshot');
  DelTree(Folder + '\History', True, True, True);
  RemoveDir(Folder);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usAppMutexCheck then
  begin
    App := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
    Helper := App + '\{#Updater}';
    AskAboutSettings;
    while not IsClosed do
      if SuppressibleMsgBox(CustomMessage('RemoveBusy'), mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then
        Abort;
  end
  else if CurUninstallStep = usUninstall then
  begin
    RemoveVersion(App + '\Screenshot.old');
    RemoveDir(App + '\Screenshot.old');
    RemoveVersion(App);
    RemoveTraces;
    if DeletesSettings then
      RemoveSettings;
  end;
end;
