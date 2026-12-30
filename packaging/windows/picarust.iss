; Inno Setup szkript a windowsos PicaRust-telepítőhöz (#274).
;
; A PicasaPy telepítőjének mintájára: a program a Programok mappába kerül, nem a
; Letöltésekből fut, így ott is elindul, ahol a gép szabálya a letöltött exe-t tiltja.
;     iscc /DMyAppVersion=0.2.0 packaging\windows\picarust.iss
;
; Bemenet: target\release\picarust.exe és a packaging\dist\mellekletek mappa (a kiadás
; munkafolyamata tölti fel). Kimenet: packaging\dist\PicaRust-Setup-<verzió>.exe

#ifndef MyAppVersion
  #error A verziot a build adja at: iscc /DMyAppVersion=x.y.z
#endif

#define MyAppName "PicaRust"
#define MyAppExeName "picarust.exe"

[Setup]
; Az AppId a telepítés kiléte: erre épül a frissítés felismerése, ezért állandó.
AppId={{A1BC21FA-8D19-4709-8D6A-48CC24BB753A}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=PicaRust
AppPublisherURL=https://github.com/sanchomuzax/PicaRust
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
; rendszergazdai jog nélkül is telepíthető legyen (felhasználói profilba)
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\dist
OutputBaseFilename=PicaRust-Setup-{#MyAppVersion}
; a telepítő és az eltávolító ikonja a programé (#1147); a parancsikonok az exe ikonját mutatják
SetupIconFile=..\..\assets\logo\picarust.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=no
LicenseFile=..\..\LICENSE

[Languages]
Name: "hu"; MessagesFile: "compiler:Languages\Hungarian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; \
    GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
; az arckeresés (#704): a yunet.onnx modell és az ONNX Runtime a program mellé, a licenceikkel a
; licencek mappába; a mappa tartalma a zipével azonos
Source: "..\dist\mellekletek\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs
; az Open Sans betű licence (SIL OFL 1.1): a betű a programba van ágyazva, a szöveg mellé kerül
Source: "..\..\crates\pr-app\ui\fonts\OFL.txt"; DestDir: "{app}\licencek"; DestName: "OpenSans-OFL.txt"; Flags: ignoreversion
; az eszköztipp Liberation Sans betűjének licence (SIL OFL 1.1)
Source: "..\..\crates\pr-app\ui\fonts\OFL-Liberation.txt"; DestDir: "{app}\licencek"; DestName: "LiberationSans-OFL.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; \
    Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; \
    Flags: nowait postinstall skipifsilent
