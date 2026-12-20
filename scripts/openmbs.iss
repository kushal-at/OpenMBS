; OpenMBS 64-bit Windows Installer (Inno Setup 6)
; Build with: ISCC.exe scripts\openmbs.iss (or scripts\pack-installer.ps1)

#ifndef AppVersion
  #define AppVersion "0.2.2"
#endif
#ifndef StageDir
  #define StageDir "..\dist\openmbs-v0.2.2-windows-x64"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

#define AppName "OpenMBS"
#define AppPublisher "OpenMBS Contributors"
#define AppURL "https://github.com/kushal-at/OpenMBS"
#define AppExeName "openmbs-desktop.exe"
#define AppCliName "openmbs.exe"

[Setup]
AppId={{8D6B5A7E-3C2A-4D88-9D1C-5F7E8B21A021}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} v{#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
AllowNoIcons=yes
LicenseFile=..\LICENSE
SetupIconFile=..\crates\desktop\assets\openmbs-logo.ico
UninstallDisplayIcon={app}\{#AppExeName}
OutputDir={#OutputDir}
OutputBaseFilename=OpenMBS-v{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesEnvironment=yes
DisableProgramGroupPage=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "addtopath"; Description: "Add OpenMBS CLI (openmbs.exe) to PATH (optional)"; GroupDescription: "System Integration:"
Name: "fileassoc"; Description: "Associate .openmbs.json project files with OpenMBS"; GroupDescription: "System Integration:"

[Files]
Source: "{#StageDir}\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\{#AppCliName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\examples\*"; DestDir: "{app}\examples"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\crates\desktop\assets\openmbs-logo.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Start Menu / Windows Search shortcut
Name: "{autoprograms}\{#AppName}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\openmbs-logo.ico"; Comment: "Pre-Engineered Metal Building Design, Analysis & Drafting"
Name: "{autoprograms}\{#AppName}\OpenMBS CLI (Terminal)"; Filename: "{cmd}"; Parameters: "/K """"{app}\{#AppCliName}"" --help"""; WorkingDir: "{app}"; IconFilename: "{app}\openmbs-logo.ico"
Name: "{autoprograms}\{#AppName}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
; Optional Desktop shortcut
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\openmbs-logo.ico"; Tasks: desktopicon; Comment: "OpenMBS PEB Workbench"

[Registry]
; Optional file association for .openmbs.json (per-user or system depending on PrivilegesRequired)
Root: HKA; Subkey: "Software\Classes\.openmbs.json"; ValueType: string; ValueName: ""; ValueData: "OpenMBS.Project"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\OpenMBS.Project"; ValueType: string; ValueName: ""; ValueData: "OpenMBS Project File"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\OpenMBS.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\openmbs-logo.ico"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\OpenMBS.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""; Tasks: fileassoc

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
var
  PrefsPage: TInputOptionWizardPage;

procedure InitializeWizard();
begin
  PrefsPage := CreateInputOptionPage(
    wpSelectTasks,
    'Default Engineering Preferences',
    'Choose your initial defaults for OpenMBS.',
    'These preferences are saved to %APPDATA%\OpenMBS\preferences.json and can be changed later inside the app.',
    False, False
  );
  PrefsPage.Add('Use US Customary units (ft, lb, mph, psf) by default');
  PrefsPage.Add('Use Metric SI units (m, kg, m/s, kPa) by default');
  PrefsPage.Add('Default design method: LRFD (uncheck for ASD)');
  PrefsPage.Values[0] := True;
  PrefsPage.Values[1] := False;
  PrefsPage.Values[2] := True;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if CurPageID = PrefsPage.ID then
  begin
    if PrefsPage.Values[0] and PrefsPage.Values[1] then
    begin
      MsgBox('Please choose either US Customary OR Metric SI units, not both.', mbError, MB_OK);
      Result := False;
    end
    else if (not PrefsPage.Values[0]) and (not PrefsPage.Values[1]) then
    begin
      MsgBox('Please select a default unit system.', mbError, MB_OK);
      Result := False;
    end;
  end;
end;

function GetEnvRootKey(): Integer;
begin
  if IsAdminInstallMode then
    Result := HKLM
  else
    Result := HKCU;
end;

function GetEnvSubKey(): String;
begin
  if IsAdminInstallMode then
    Result := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
  else
    Result := 'Environment';
end;

procedure AddDirToPath(DirPath: String);
var
  CurrentPath: String;
  RootKey: Integer;
  SubKey: String;
begin
  RootKey := GetEnvRootKey();
  SubKey := GetEnvSubKey();
  if not RegQueryStringValue(RootKey, SubKey, 'Path', CurrentPath) then
    CurrentPath := '';
  if Pos(';' + Uppercase(DirPath) + ';', ';' + Uppercase(CurrentPath) + ';') > 0 then
    exit;
  if (Length(CurrentPath) > 0) and (CurrentPath[Length(CurrentPath)] <> ';') then
    CurrentPath := CurrentPath + ';';
  CurrentPath := CurrentPath + DirPath;
  RegWriteExpandStringValue(RootKey, SubKey, 'Path', CurrentPath);
end;

procedure RemoveDirFromPath(DirPath: String);
var
  CurrentPath, UpperDir, Part, ResultPath: String;
  RootKey: Integer;
  SubKey: String;
  P: Integer;
begin
  RootKey := GetEnvRootKey();
  SubKey := GetEnvSubKey();
  if not RegQueryStringValue(RootKey, SubKey, 'Path', CurrentPath) then
    exit;
  UpperDir := Uppercase(DirPath);
  ResultPath := '';
  while Length(CurrentPath) > 0 do
  begin
    P := Pos(';', CurrentPath);
    if P > 0 then
    begin
      Part := Copy(CurrentPath, 1, P - 1);
      Delete(CurrentPath, 1, P);
    end
    else
    begin
      Part := CurrentPath;
      CurrentPath := '';
    end;
    if (Length(Part) > 0) and (Uppercase(Part) <> UpperDir) then
    begin
      if Length(ResultPath) > 0 then
        ResultPath := ResultPath + ';';
      ResultPath := ResultPath + Part;
    end;
  end;
  RegWriteExpandStringValue(RootKey, SubKey, 'Path', ResultPath);
end;

function EscapeJson(S: String): String;
begin
  Result := S;
  StringChangeEx(Result, '\', '\\', True);
  StringChangeEx(Result, '"', '\"', True);
end;

procedure WritePreferences();
var
  PrefsDir, PrefsFile, UnitSys, DesignMethod, Json: String;
begin
  PrefsDir := ExpandConstant('{userappdata}\OpenMBS');
  ForceDirectories(PrefsDir);
  PrefsFile := PrefsDir + '\preferences.json';
  if PrefsPage.Values[1] then
    UnitSys := 'MetricSI'
  else
    UnitSys := 'ImperialUS';
  if PrefsPage.Values[2] then
    DesignMethod := 'LRFD'
  else
    DesignMethod := 'ASD';
  Json := '{' + #13#10 +
          '  "unit_system": "' + UnitSys + '",' + #13#10 +
          '  "design_method": "' + DesignMethod + '",' + #13#10 +
          '  "install_dir": "' + EscapeJson(ExpandConstant('{app}')) + '",' + #13#10 +
          '  "version": "{#AppVersion}"' + #13#10 +
          '}' + #13#10;
  SaveStringToFile(PrefsFile, Json, False);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    WritePreferences();
    if WizardIsTaskSelected('addtopath') then
      AddDirToPath(ExpandConstant('{app}'));
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveDirFromPath(ExpandConstant('{app}'));
end;
