; Windows installer (Inno Setup 6) for people who would rather download and
; run a setup file than paste a PowerShell command. CI builds it from dist\
; after build.ps1 and the Package step:
;
;   ISCC.exe /DAppVersion=0.3.0 scripts\openchroma.iss
;
; It installs the same way install.ps1 does, by running the package's
; `openchroma service install`, and adds OpenChroma to Windows' "Installed
; apps" so it can be removed from there.

#ifndef AppVersion
  #define AppVersion "dev"
#endif

[Setup]
; Never change AppId: Windows finds the installed copy by it, and
; service.rs keeps its "Installed apps" version current after app updates.
AppId={{53E8C27E-7358-48D7-94AD-EA1409B9ECA5}
AppName=OpenChroma
AppVersion={#AppVersion}
AppVerName=OpenChroma {#AppVersion}
AppPublisher=OpenChroma
AppPublisherURL=https://github.com/nickolasdeluca/open-chroma
; `service install` always uses %ProgramFiles%\OpenChroma, so don't offer
; another folder.
DefaultDirName={autopf}\OpenChroma
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
SetupIconFile=..\crates\openchroma-app\icon.ico
UninstallDisplayIcon={app}\openchroma-app.exe
UninstallDisplayName=OpenChroma
OutputDir=..\out
OutputBaseFilename=OpenChroma-{#AppVersion}-setup
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Tasks]
Name: stoprazer; Description: "Stop and disable Razer's Chroma SDK services. They fight OpenChroma for your devices and games. (Undo: razer-services.ps1 restore)"; Check: RazerInstalled

[Files]
Source: "..\dist\*"; DestDir: "{app}"; Flags: ignoreversion

[Run]
Filename: "{app}\openchroma-app.exe"; Description: "Open OpenChroma"; Flags: postinstall nowait skipifsilent runasoriginaluser

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM openchroma-app.exe"; Flags: runhidden; RunOnceId: "CloseApp"
Filename: "{app}\openchroma.exe"; Parameters: "sdk uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "SdkUninstall"
Filename: "{app}\openchroma.exe"; Parameters: "service uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "ServiceUninstall"

[Code]
function RazerInstalled: Boolean;
begin
  Result := RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\Razer Chroma SDK Service')
    or RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\Razer Chroma SDK Server');
end;

// The running service and app lock their files; stop them before copying.
// `service install` starts the service again.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM openchroma-app.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\net.exe'), 'stop OpenChroma', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep <> ssPostInstall then
    Exit;
  // Razer's service holds the SDK port, so stop it before ours starts.
  if WizardIsTaskSelected('stoprazer') then
  begin
    WizardForm.StatusLabel.Caption := 'Stopping Razer''s Chroma SDK services...';
    Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
      ExpandConstant('-NoProfile -ExecutionPolicy Bypass -File "{app}\razer-services.ps1" disable'),
      '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
  WizardForm.StatusLabel.Caption := 'Installing the OpenChroma service...';
  if not Exec(ExpandConstant('{app}\openchroma.exe'), 'service install', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    MsgBox('The OpenChroma service could not be installed (exit code ' + IntToStr(Code) + '). ' +
      'To see why, run this from an administrator terminal:' + #13#10#13#10 +
      '"' + ExpandConstant('{app}') + '\openchroma.exe" service install', mbError, MB_OK);
end;
