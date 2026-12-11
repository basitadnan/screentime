; Inno Setup script for Screentime.
;
; Build with:
;   "C:\Users\<you>\AppData\Local\Programs\Inno Setup 6\ISCC.exe" installer\screentime.iss
; which writes dist\Screentime-<version>-setup.exe (git-ignored) after
; `cargo build --release`.
;
; Per-user install, no UAC: files land in %LOCALAPPDATA%\Programs\Screentime,
; the Run value starts the tracker at login, and uninstalling removes the Run
; value but never touches %LOCALAPPDATA%\screentime (the user's data).

#define AppName "Screentime"
#define AppVersion "1.0.1"
#define AppExe "screentime-app.exe"

[Setup]
AppId={{B7C4A1E2-5D3F-4A88-9C21-6E0B4F7D9A13}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Abdul Basit Adnan
AppPublisherURL=https://github.com/basitadnan/screentime
AppSupportURL=https://github.com/basitadnan/screentime/issues
AppUpdatesURL=https://github.com/basitadnan/screentime/releases
DefaultDirName={localappdata}\Programs\Screentime
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Screentime-{#AppVersion}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
; Upgrades must replace screentime-tracker.exe while it is running.
CloseApplications=force
RestartApplications=no
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
SetupLogging=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\screentime-app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\screentime-tracker.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\screentime.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\PRIVACY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; \
    ValueName: "Screentime"; ValueData: """{app}\screentime-tracker.exe"""; Flags: uninsdeletevalue

[Run]
Filename: "{app}\screentime-tracker.exe"; Flags: nowait runhidden
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; \
    Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\screentime.exe"; Parameters: "stop"; Flags: runhidden; RunOnceId: "StopTracker"
