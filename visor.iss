[Setup]
AppId=VisorRust.4257B1F0
AppName=Visor
AppVersion=1.12.0
DefaultDirName={localappdata}\Programs\VisorRust
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0.17763
WizardStyle=modern
DisableWelcomePage=no
WizardImageFile=marca\asistente.bmp
WizardSmallImageFile=marca\cabecera.bmp
WizardImageStretch=yes
VersionInfoVersion=1.12.0.0
VersionInfoDescription=Visor • Fotos y videos
AppPublisher=Visor
AppVerName=Visor 1.12.0
UninstallDisplayName=Visor · Fotos y videos
UsePreviousAppDir=yes
UsePreviousTasks=yes
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\visor.exe
SetupIconFile=vendor\visor.ico
OutputBaseFilename=Visor-1.12.0-x64
OutputDir=dist
Compression=lzma2/fast
SolidCompression=yes
ChangesAssociations=yes
AppMutex=Local\VisorRust.4257B1F0
[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
[Messages]
SetupWindowTitle=Visor  ·  Instalación y actualización
WelcomeLabel1=Te damos la bienvenida a Visor
WelcomeLabel2=Fotos, videos y conversión de imágenes en un solo lugar.%n%nEl asistente instalará Visor 1.12.0 para tu cuenta de Windows. Si ya lo usás, se conservarán tus ajustes.%n%nCerrá Visor antes de continuar.
WizardReady=Todo listo para instalar Visor
ReadyLabel1=Revisá tus opciones antes de continuar.
ButtonInstall=&Instalar Visor
FinishedHeadingLabel=Visor está listo
FinishedLabel=Presioná Ctrl + E para convertir una foto o Ctrl + , para personalizar el visor.
[Tasks]
Name: "desktopicon"; Description: "Crear un acceso directo en el escritorio"; Flags: unchecked
[InstallDelete]
Type: files; Name: "{app}\yt-dlp.exe"; Check: LegacyDownloader
[Files]
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "DECODIFICADORES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "dist\Visor-1.12.0-fuentes.zip"; DestDir: "{app}"; Flags: ignoreversion
Source: "vendor\vulkan-1.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "vendor\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "target\release\visor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "vendor\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "licencias\*"; DestDir: "{app}\licencias"; Flags: recursesubdirs ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\Visor"; Filename: "{app}\visor.exe"
Name: "{userdesktop}\Visor"; Filename: "{app}\visor.exe"; Tasks: desktopicon
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "VisorRust"; ValueType: none; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\VisorRust.Media"; ValueType: string; ValueData: "Foto o video"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\VisorRust.Media\DefaultIcon"; ValueType: string; ValueData: """{app}\visor.exe"",0"
Root: HKCU; Subkey: "Software\Classes\VisorRust.Media\shell\open\command"; ValueType: string; ValueData: """{app}\visor.exe"" ""%1"""
Root: HKCU; Subkey: "Software\VisorRust"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\VisorRust\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Visor"
Root: HKCU; Subkey: "Software\VisorRust\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Fotos, animaciones y videos"
Root: HKCU; Subkey: "Software\VisorRust\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\visor.exe"",0"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "VisorRust"; ValueData: "Software\VisorRust\Capabilities"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".jpg"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.jpg\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".jpeg"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.jpeg\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".gif"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.gif\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".png"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.png\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".webp"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.webp\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".bmp"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.bmp\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".tif"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.tif\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".tiff"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.tiff\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mp4"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.mp4\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mov"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.mov\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".mkv"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.mkv\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".webm"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.webm\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".avi"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.avi\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
#ifndef Sinjxl
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".jxl"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.jxl\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
#endif
#ifndef Sinavif
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".avif"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.avif\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
#endif
#ifndef Sinraw
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".dng"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.dng\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".arw"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.arw\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".nef"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.nef\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".nrw"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.nrw\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cr2"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.cr2\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cr3"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.cr3\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".crw"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.crw\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".raf"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.raf\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rw2"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.rw2\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".orf"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.orf\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pef"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.pef\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".srw"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.srw\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rwl"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.rwl\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\VisorRust\Capabilities\FileAssociations"; ValueType: string; ValueName: ".raw"; ValueData: "VisorRust.Media"
Root: HKCU; Subkey: "Software\Classes\.raw\OpenWithProgids"; ValueName: "VisorRust.Media"; ValueType: string; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
#endif
[Run]
Filename: "{app}\visor.exe"; Description: "Abrir Visor"; Flags: postinstall skipifsilent nowait
Filename: "ms-settings:defaultapps"; Description: "Elegir Visor en Aplicaciones predeterminadas"; Flags: postinstall shellexec skipifsilent nowait unchecked
[UninstallDelete]
Type: files; Name: "{localappdata}\VisorRust\sin-actualizaciones"
Type: files; Name: "{localappdata}\VisorRust\controles.txt"
Type: files; Name: "{localappdata}\VisorRust\Actualizaciones\Visor-*.exe"
Type: dirifempty; Name: "{localappdata}\VisorRust\Actualizaciones"
Type: files; Name: "{localappdata}\VisorRust\tema.txt"
Type: files; Name: "{localappdata}\VisorRust\acento.txt"
Type: files; Name: "{localappdata}\VisorRust\acento-ui.txt"
Type: files; Name: "{localappdata}\VisorRust\tema-ui.txt"
Type: files; Name: "{localappdata}\VisorRust\recent.json"
Type: files; Name: "{localappdata}\VisorRust\favoritos.json"
Type: files; Name: "{localappdata}\VisorRust\volumen.txt"
Type: files; Name: "{localappdata}\VisorRust\visor.log"
Type: files; Name: "{localappdata}\VisorRust\visor.1.log"
Type: dirifempty; Name: "{localappdata}\VisorRust"





[Code]
function LegacyDownloader: Boolean;
var
  OldFile: String;
begin
  OldFile := ExpandConstant('{app}\yt-dlp.exe');
  Result := False;
  if FileExists(OldFile) then
    Result := CompareText(GetSHA256OfFile(OldFile), '4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6') = 0;
end;
