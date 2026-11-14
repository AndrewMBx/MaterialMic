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
WizardStyle=modern dynamic
WizardImageFile=images\side_164.bmp,images\side_246.bmp,images\side_328.bmp
WizardSmallImageFile=images\small_55.bmp,images\small_82.bmp,images\small_110.bmp
DisableWelcomePage=no
DisableDirPage=auto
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

[CustomMessages]
brazilianportuguese.CableTask=Instalar o VB-CABLE (faz o celular aparecer como microfone)
english.CableTask=Install VB-CABLE (makes the phone show up as a microphone)
brazilianportuguese.CableGroup=Microfone virtual
english.CableGroup=Virtual microphone
brazilianportuguese.CableDownloading=Baixando o VB-CABLE...
english.CableDownloading=Downloading VB-CABLE...
brazilianportuguese.CableFailed=O VB-CABLE nao pode ser baixado agora. O Material Mic instala depois, pelo botao dentro do app.
english.CableFailed=VB-CABLE could not be downloaded now. Material Mic can install it later from a button in the app.
brazilianportuguese.CableDone=O VB-CABLE foi instalado. Se o Windows pedir, reinicie o computador para o microfone aparecer.
english.CableDone=VB-CABLE is installed. If Windows asks, restart the computer for the microphone to show up.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: "cable"; Description: "{cm:CableTask}"; GroupDescription: "{cm:CableGroup}"; Check: not CableInstalled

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

const
  CablePackage = 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip';

var
  DownloadPage: TDownloadWizardPage;
  CableReady: Boolean;

{ VB-CABLE puts its driver in the system folder. }
function CableInstalled: Boolean;
var
  Found: TFindRec;
begin
  Result := False;
  if FindFirst(ExpandConstant('{sys}\drivers\vbaudio_cable*.sys'), Found) then
  begin
    Result := True;
    FindClose(Found);
  end;
end;

procedure InitializeWizard;
begin
  DownloadPage := CreateDownloadPage(SetupMessage(msgWizardPreparing), ExpandConstant('{cm:CableDownloading}'), nil);
end;

{ The package is fetched before the files are copied; if it cannot be, the install goes on without it. }
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpReady) and WizardIsTaskSelected('cable') then
  begin
    DownloadPage.Clear;
    DownloadPage.Add(CablePackage, 'vbcable.zip', '');
    DownloadPage.Show;
    try
      try
        DownloadPage.Download;
        CableReady := True;
      except
        CableReady := False;
        if not WizardSilent then
          MsgBox(ExpandConstant('{cm:CableFailed}'), mbInformation, MB_OK);
      end;
    finally
      DownloadPage.Hide;
    end;
  end;
end;

{ Unpacks the package and runs VB-Audio's own installer (it asks Windows for permission). }
procedure InstallCable;
var
  Dir, Setup: String;
  Code: Integer;
begin
  Dir := ExpandConstant('{tmp}\vbcable');
  ForceDirectories(Dir);
  Exec(ExpandConstant('{sys}\tar.exe'), '-xf "' + ExpandConstant('{tmp}\vbcable.zip') + '" -C "' + Dir + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if IsWin64 then
    Setup := Dir + '\VBCABLE_Setup_x64.exe'
  else
    Setup := Dir + '\VBCABLE_Setup.exe';
  if FileExists(Setup) then
  begin
    if ShellExec('runas', Setup, '-i -h', Dir, SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
      if not WizardSilent then
        MsgBox(ExpandConstant('{cm:CableDone}'), mbInformation, MB_OK);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and CableReady then
    InstallCable;
end;
