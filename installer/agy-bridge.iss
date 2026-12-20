#ifndef AppVersion
  #define AppVersion "1.0.29"
#endif

[Setup]
AppId={{7A9E4D2F-5C8B-4E3A-91D6-3F2A8C1E7B40}}
AppName=agy-bridge
AppVersion={#AppVersion}
AppVerName=agy-bridge {#AppVersion}
AppPublisher=agy-bridge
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
Name: "{autoprograms}\agy-bridge"; Filename: "{app}\agy-bridge.exe"; Parameters: "serve --open"; IconFilename: "{app}\agy-bridge.exe"
Name: "{autoprograms}\Uninstall agy-bridge"; Filename: "{uninstallexe}"
Name: "{autodesktop}\agy-bridge"; Filename: "{app}\agy-bridge.exe"; Parameters: "serve --open"; IconFilename: "{app}\agy-bridge.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "agy-bridge"; ValueData: """{app}\agy-bridge.exe"" serve"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\agy-bridge.exe"; Parameters: "serve --open"; Description: "Launch agy-bridge"; Flags: nowait postinstall skipifsilent
Filename: "{app}\agy-bridge.exe"; Parameters: "serve"; Flags: nowait skipifnotsilent

[Code]
procedure StopRunningBridge();
var
  ResultCode: Integer;
begin
  // During silent auto-upgrades, give the running bridge time to finish its
  // graceful shutdown and cleanly remove its system tray icon before force-killing.
  if WizardSilent() then
    Sleep(1500);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM agy-bridge.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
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
