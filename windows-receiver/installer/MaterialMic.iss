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
; A running copy is closed for the update and started again afterwards.
CloseApplications=yes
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
