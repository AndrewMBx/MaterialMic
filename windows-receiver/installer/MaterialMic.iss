; Installer for the Material Mic receiver (built by CI with Inno Setup; version comes from /DAppVersion).
; It installs for the current person only (no administrator needed), adds the Start menu entry and
; an entry in "Installed apps" to remove it, and starts the app when it is done.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{6B3F2D71-6C1E-4B0E-9A53-4D1E7B0A4F10}
AppName=Material Mic
AppVersion={#AppVersion}
AppPublisher=AndrewMB
AppPublisherURL=https://github.com/AndrewMBx/MaterialMic
DefaultDirName={localappdata}\Programs\Material Mic
DefaultGroupName=Material Mic
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputBaseFilename=MaterialMic-Setup
OutputDir=..\target\installer
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\MaterialMic-Receiver.exe
; A running copy is closed by the code below (the receiver lives in the tray, where Windows' own
; "close the applications" step cannot reach it and only stops to ask).
CloseApplications=no
RestartApplications=no
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\materialmic-receiver.exe"; DestDir: "{app}"; DestName: "MaterialMic-Receiver.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Material Mic"; Filename: "{app}\MaterialMic-Receiver.exe"
Name: "{autodesktop}\Material Mic"; Filename: "{app}\MaterialMic-Receiver.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\MaterialMic-Receiver.exe"; Description: "{cm:LaunchProgram,Material Mic}"; Flags: nowait postinstall skipifsilent

[Code]
const
  ExeName = 'MaterialMic-Receiver.exe';

{ Asks the running receiver to close, waits a little, then ends it if it is still there. }
procedure CloseReceiver;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM ' + ExeName, '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(800);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM ' + ExeName, '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(300);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseReceiver;
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    CloseReceiver;
end;
