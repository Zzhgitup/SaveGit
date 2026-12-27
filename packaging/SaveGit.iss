#define AppVer "0.2.0"

[Setup]
AppId={{9345BE8F-8DCC-4A0B-8337-D297D5FFAC9C}
AppName=SaveGit
AppVersion={#AppVer}
VersionInfoVersion={#AppVer}.0
AppPublisher=Zzhgitup
AppPublisherURL=https://github.com/Zzhgitup/SaveGit
AppSupportURL=https://github.com/Zzhgitup/SaveGit/issues
AppUpdatesURL=https://github.com/Zzhgitup/SaveGit/releases
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DefaultDirName={localappdata}\Programs\SaveGit
DisableDirPage=yes
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\SaveGit.exe
SetupIconFile=..\desktop\icons\icon.ico
OutputDir=..\out\release
OutputBaseFilename=SaveGit-{#AppVer}-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Share a mutex with SaveGit 0.1 and 0.2. Never close an active backup automatically.
AppMutex=wails-app-daa74455-17e2-47b9-adab-a5cc41ba057asim
CloseApplications=no
RestartApplications=no

[Languages]
Name: "zh"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\out\SaveGit.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "..\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}"

[Icons]
Name: "{userprograms}\SaveGit"; Filename: "{app}\SaveGit.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\SaveGit"; Filename: "{app}\SaveGit.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\SaveGit.exe"; Description: "{cm:LaunchProgram,SaveGit}"; Flags: postinstall nowait skipifsilent
