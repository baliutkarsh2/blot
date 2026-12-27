; The Windows installer. It needs no administrator and changes nothing outside
; Blot's own folder, the Start menu and the entry that starts it with Windows.

#define Exe "..\target\release\blot.exe"
#define Version GetVersionNumbersString(Exe)

[Setup]
AppId={{7B0C5B1E-5C3F-4E0B-9B57-1D0B6A2F4C11}
AppName=Blot
AppVersion={#Version}
AppVerName=Blot
AppPublisher=Utkarsh Bali
AppPublisherURL=https://github.com/baliutkarsh2/blot
AppSupportURL=https://github.com/baliutkarsh2/blot/issues
VersionInfoVersion={#Version}
VersionInfoDescription=Blot Setup
PrivilegesRequired=lowest
MinVersion=10.0.19041
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={localappdata}\Programs\Blot
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
CloseApplications=yes
RestartApplications=no
UninstallDisplayIcon={app}\Blot.exe
UninstallDisplayName=Blot
SetupIconFile=..\assets\blot.ico
WizardStyle=modern
WizardImageFile=side.png
WizardSmallImageFile=..\assets\blot.png
OutputDir=..\out\release
OutputBaseFilename=Blot-Setup
SolidCompression=yes

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "Blot.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY.md"; DestDir: "{app}"; DestName: "THIRD-PARTY.txt"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Blot"; Filename: "{app}\Blot.exe"

[Run]
Filename: "{app}\Blot.exe"; Description: "Let Blot out"; Flags: nowait postinstall skipifsilent
Filename: "{app}\Blot.exe"; Flags: nowait skipifnotsilent

[Messages]
ReadyLabel1=Blot is ready to move in.
ReadyLabel2b=It will live on your screen and be there each time Windows starts. Right click it to change that.
FinishedHeadingLabel=Blot has moved in
FinishedLabel=Drag a file onto it and it eats the file, which only moves it to the Recycle Bin. Click its belly to get the file back.
FinishedLabelNoIcons=Drag a file onto it and it eats the file, which only moves it to the Recycle Bin. Click its belly to get the file back.
ConfirmUninstall=Should Blot move out?
UninstalledAll=Blot has moved out. Anything it ate is still in your Recycle Bin.

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  CloseMessage = 16;

function FindWindow(ClassName, Title: String): HWND;
  external 'FindWindowW@user32.dll stdcall';

function IsRunning: Boolean;
begin
  Result := CheckForMutexes('Local\Blot is running');
end;

// Asks a running Blot to save and leave. It may be in the middle of a file, so
// it gets half a minute and is never forced.
function SayGoodbye: Boolean;
var
  Tries: Integer;
begin
  if IsRunning then
    PostMessage(FindWindow('BlotControl', 'Blot'), CloseMessage, 0, 0);
  for Tries := 1 to 300 do begin
    if not IsRunning then
      break;
    Sleep(100);
  end;
  Result := not IsRunning;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not SayGoodbye then
    Result := 'Blot is still busy with a file. Please try again in a moment.';
end;

function StartsWithWindows: Boolean;
var
  Told: AnsiString;
begin
  Result := RegValueExists(HKCU, RunKey, 'Blot');
  // The first byte is odd when Task Manager has switched it off.
  if RegQueryBinaryValue(HKCU, ApprovedKey, 'Blot', Told) and (Length(Told) > 0) then
    Result := Result and (Ord(Told[1]) mod 2 = 0);
end;

procedure Forget;
var
  Home: String;
begin
  // Only files that Blot made, by name. Nothing else in there is touched.
  Home := ExpandConstant('{localappdata}\Blot\');
  DeleteFile(Home + 'blot.txt');
  DeleteFile(Home + 'blot.old');
  DeleteFile(Home + 'blot.part');
  DeleteFile(Home + 'settings.txt');
  DeleteFile(Home + 'settings.old');
  DeleteFile(Home + 'settings.part');
  DeleteFile(Home + 'meals.txt');
  DeleteFile(Home + 'meals.old');
  DeleteFile(Home + 'meals.part');
  DeleteFile(Home + 'eating.txt');
  DeleteFile(Home + 'diary.txt');
  DeleteFile(Home + 'diary.old');
  DeleteFile(Home + 'diary.part');
  DeleteFile(Home + 'trouble.txt');
  DeleteFile(Home + 'login.txt');
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Too: Boolean;
begin
  if Step <> usUninstall then
    exit;
  if not SayGoodbye then begin
    SuppressibleMsgBox('Blot is still busy with a file. Please try again in a moment.', mbError, MB_OK, IDOK);
    Abort;
  end;
  // Moving in again starts it with Windows again, unless that was turned off.
  if StartsWithWindows then
    DeleteFile(ExpandConstant('{localappdata}\Blot\login.txt'));
  RegDeleteValue(HKCU, RunKey, 'Blot');
  RegDeleteValue(HKCU, ApprovedKey, 'Blot');
  Too := False;
  if not UninstallSilent then
    Too := MsgBox('Should Blot also forget everything it learned?' + #13#10 + #13#10 +
      'Choose No to keep its memories in case it comes back.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
  if Too then
    Forget;
  RemoveDir(ExpandConstant('{localappdata}\Blot'));
end;
