; Inno Setup 6 installer script for LiteRightC.
; Supports overwrite / in-place upgrades, remembers the previous install path
; across updates, and automatically terminates any running LiteRightC.exe before
; replacing files.

#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

#define MyAppName "LiteRightC"
#define MyAppExeName "LiteRightC.exe"
#define MyAppPublisher "onllovtxy"
#define MyAppURL "https://github.com/onllovtxy/LiteRightC"

[Setup]
AppId={{C8D4F1A2-7E93-4B61-A520-91F3E6B84D02}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
VersionInfoVersion={#MyAppVersion}.0
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={code:GetDefaultInstallDir}
UsePreviousAppDir=yes
UsePreviousTasks=yes
DisableDirPage=no
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=LiteRightC-{#MyAppVersion}-x86_64-setup
SetupIconFile=..\assets\LiteRightC.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
CloseApplicationsFilter={#MyAppExeName}
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "wtconfig"; Description: "自动配置 Windows Terminal（开启选中即复制并绑定快捷分屏）"; GroupDescription: "配置选项:"
Name: "autostart"; Description: "开机自动启动 {#MyAppName}"; GroupDescription: "启动与快捷方式:"
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "启动与快捷方式:"; Flags: unchecked

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\install-wt-settings.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; Persist install location and version explicitly so future upgrades always remember the last path
Root: HKCU; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Version"; ValueData: "{#MyAppVersion}"
; Auto-start entry (also updated automatically if user changes install directory during upgrade)
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: """{app}\{#MyAppExeName}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\install-wt-settings.ps1"""; StatusMsg: "正在配置 Windows Terminal..."; Flags: runhidden waituntilterminated; Tasks: wtconfig
Filename: "{app}\{#MyAppExeName}"; Description: "立即启动 {#MyAppName}"; Flags: nowait postinstall skipifsilent

[Code]
function GetDefaultInstallDir(Param: string): string;
var
  SavedDir: string;
begin
  { Prefer explicitly saved install directory from previous installation }
  if RegQueryStringValue(HKCU, 'Software\{#MyAppName}', 'InstallDir', SavedDir) and (SavedDir <> '') then
  begin
    Result := SavedDir;
    Exit;
  end;
  if RegQueryStringValue(HKLM, 'Software\{#MyAppName}', 'InstallDir', SavedDir) and (SavedDir <> '') then
  begin
    Result := SavedDir;
    Exit;
  end;
  Result := ExpandConstant('{autopf}\{#MyAppName}');
end;

function IsProcessRunning(const ExeName: string): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(
    ExpandConstant('{cmd}'),
    '/c tasklist /FI "IMAGENAME eq ' + ExeName + '" /NH | find /I "' + ExeName + '" >nul',
    '',
    SW_HIDE,
    ewWaitUntilTerminated,
    ResultCode
  ) and (ResultCode = 0);
end;

procedure KillRunningApp(const ExeName: string);
var
  ResultCode: Integer;
begin
  Exec(
    ExpandConstant('{sys}\taskkill.exe'),
    '/F /T /IM ' + ExeName,
    '',
    SW_HIDE,
    ewWaitUntilTerminated,
    ResultCode
  );
  Sleep(450);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if IsProcessRunning('{#MyAppExeName}') then
  begin
    if WizardSilent then
    begin
      KillRunningApp('{#MyAppExeName}');
    end
    else if MsgBox(
      '{#MyAppName} 正在运行中。' + #13#10 +
      '点击「是」自动关闭旧进程并继续覆盖安装，点击「否」取消安装。',
      mbConfirmation,
      MB_YESNO
    ) = IDYES then
    begin
      KillRunningApp('{#MyAppExeName}');
      if IsProcessRunning('{#MyAppExeName}') then
        Result := '无法关闭正在运行的 {#MyAppName} 进程，请在任务管理器中手动结束后重试。';
    end
    else
    begin
      Result := '因 {#MyAppName} 仍在运行，已取消安装。';
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  RunVal: string;
begin
  { If user unchecked autostart during overwrite, keep existing Run key in sync if it still points to old path }
  if (CurStep = ssPostInstall) and (not WizardIsTaskSelected('autostart')) then
  begin
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', '{#MyAppName}', RunVal) then
    begin
      if RunVal <> '' then
      begin
        RegWriteStringValue(
          HKCU,
          'Software\Microsoft\Windows\CurrentVersion\Run',
          '{#MyAppName}',
          '"' + ExpandConstant('{app}\{#MyAppExeName}') + '"'
        );
      end;
    end;
  end;
end;

function InitializeUninstall(): Boolean;
begin
  Result := True;
  if IsProcessRunning('{#MyAppExeName}') then
  begin
    if UninstallSilent then
    begin
      KillRunningApp('{#MyAppExeName}');
    end
    else if MsgBox(
      '{#MyAppName} 正在运行中，是否关闭它并继续卸载？',
      mbConfirmation,
      MB_YESNO
    ) = IDYES then
    begin
      KillRunningApp('{#MyAppExeName}');
    end
    else
    begin
      Result := False;
    end;
  end;
end;
