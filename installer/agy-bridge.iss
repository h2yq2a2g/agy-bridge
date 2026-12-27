#ifndef AppVersion
  #define AppVersion "1.0.33"
#endif

[Setup]
AppId={{7A9E4D2F-5C8B-4E3A-91D6-3F2A8C1E7B40}}
AppName=agy-bridge
AppVersion={#AppVersion}
AppVerName=agy-bridge {#AppVersion}
AppPublisher=h2yq2a2g
AppPublisherURL=https://github.com/h2yq2a2g/agy-bridge
AppSupportURL=https://github.com/h2yq2a2g/agy-bridge/issues
AppUpdatesURL=https://github.com/h2yq2a2g/agy-bridge/releases
DefaultDirName={localappdata}\Programs\agy-bridge
DefaultGroupName=agy-bridge
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=agy-bridge-setup-v{#AppVersion}
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\agy-bridge.exe
UninstallDisplayName=agy-bridge
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "Start agy-bridge automatically when Windows starts"; GroupDescription: "Startup:"; Flags: checkedonce

[Files]
Source: "..\target\release\agy-bridge.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\agy-bridge"; Filename: "{app}\agy-bridge.exe"; Parameters: "serve --open"; WorkingDir: "{app}"; IconFilename: "{app}\agy-bridge.exe"
Name: "{autoprograms}\Uninstall agy-bridge"; Filename: "{uninstallexe}"
Name: "{autodesktop}\agy-bridge"; Filename: "{app}\agy-bridge.exe"; Parameters: "serve --open"; WorkingDir: "{app}"; IconFilename: "{app}\agy-bridge.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "agy-bridge"; ValueData: """{app}\agy-bridge.exe"" serve"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\agy-bridge.exe"; Parameters: "serve --open"; WorkingDir: "{app}"; Description: "Launch agy-bridge"; Flags: nowait postinstall skipifsilent
Filename: "{app}\agy-bridge.exe"; Parameters: "serve"; WorkingDir: "{app}"; Flags: nowait skipifnotsilent

[Code]
procedure StopRunningBridge();
var
  TargetExe: String;
  EscapedExe: String;
  PsExe: String;
  PsArgs: String;
  ResultCode: Integer;
begin
  // During silent auto-upgrades, give the running bridge time to finish its
  // graceful shutdown (450ms delay + 800ms tray teardown) before fallback stop.
  if WizardSilent() then
    Sleep(2500);

  TargetExe := ExpandConstant('{app}\agy-bridge.exe');
  if not FileExists(TargetExe) then
    Exit;

  // Stop only processes matching {app}\agy-bridge.exe so unrelated/dev builds survive.
  EscapedExe := TargetExe;
  StringChangeEx(EscapedExe, '''', '''''', True);

  PsExe := ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe');
  PsArgs := '-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "' +
    '$target = [System.IO.Path]::GetFullPath(''' + EscapedExe + '''); ' +
    '$procs = @(Get-Process -Name agy-bridge -ErrorAction SilentlyContinue | ' +
    'Where-Object { $_.Path -and [string]::Equals([System.IO.Path]::GetFullPath($_.Path), $target, [System.StringComparison]::OrdinalIgnoreCase) }); ' +
    'if ($procs.Count -eq 0) { exit 0 }; ' +
    'foreach ($p in $procs) { $null = $p.CloseMainWindow() }; ' +
    'Start-Sleep -Milliseconds 500; ' +
    'foreach ($p in $procs) { if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue } }; ' +
    'exit 0"';

  if not Exec(PsExe, PsArgs, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    Log('StopRunningBridge: failed to launch PowerShell for ' + TargetExe)
  else if ResultCode <> 0 then
    Log('StopRunningBridge: PowerShell exited with code ' + IntToStr(ResultCode) + ' for ' + TargetExe);

  Sleep(300);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningBridge();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopRunningBridge();
  Result := True;
end;
