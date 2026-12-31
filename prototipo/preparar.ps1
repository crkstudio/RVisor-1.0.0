$ErrorActionPreference='Stop'
$dir = Join-Path $PSScriptRoot vendor
New-Item -ItemType Directory -Force $dir | Out-Null
$pkg=Join-Path $dir mpv.7z
$dll=Join-Path $dir libmpv-2.dll
if (!(Test-Path $pkg)) {
    Invoke-WebRequest 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z' -OutFile $pkg
}
if ((Get-FileHash $pkg).Hash -ne '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5') { throw 'Paquete incorrecto' }
if (!(Test-Path $dll)) { tar -xf $pkg -C $dir libmpv-2.dll }
if ((Get-FileHash $dll).Hash -ne '0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A') { throw 'DLL incorrecta' }
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -prerelease -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$bin = (Get-Item "$vs\VC\Tools\MSVC\*\bin\Hostx64\x64" | Sort-Object FullName -Descending | Select-Object -First 1).FullName
$def=Join-Path $dir mpv.def
@('LIBRARY libmpv-2.dll','EXPORTS') | Set-Content $def -Encoding ascii
& "$bin\dumpbin.exe" /exports $dll | ForEach-Object {
    if ($_ -match '\s(mpv_\w+)$') { $Matches[1] }
} | Add-Content $def -Encoding ascii
& "$bin\lib.exe" "/def:$def" /machine:x64 "/out:$dir\mpv.lib"
if ($LASTEXITCODE) { throw 'Falló lib.exe' }
foreach ($profile in 'release','debug') {
    $dest=Join-Path $PSScriptRoot "target/$profile"
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item $dll $dest
}
