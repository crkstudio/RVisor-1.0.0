param([string]$ISCC='ISCC.exe',[switch]$Publicar)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
New-Item -ItemType Directory -Force dist |Out-Null
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Compilación fallida' }
.\licencias.ps1
foreach ($dll in 'libmpv-2.dll','vulkan-1.dll','vcruntime140.dll') {
    if ((Get-FileHash "vendor/$dll").Hash -ne (Get-FileHash "target/release/$dll").Hash){throw "Repetí preparar.ps1 para $dll"}
}
if ((Get-FileHash 'vendor/libmpv-2.dll').Hash -ne '0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A'){throw 'libmpv incorrecta'}
$base='Visor-1.12.0'
tar -a -cf "dist/$base-fuentes.zip" --exclude=__pycache__ --exclude=target LICENSE README.md DECODIFICADORES.md src examples deps marca fonts build.rs Cargo.toml Cargo.lock preparar.ps1 licencias.ps1 empaquetar.ps1 licencias visor.iss tests medidas prototipo .gitignore
if ($LASTEXITCODE) {throw 'ZIP de fuentes'}
& $ISCC /Q visor.iss
if ($LASTEXITCODE) {throw 'ISCC'}
tar -a -cf "dist/$base-portatil-x64.zip" LICENSE README.md DECODIFICADORES.md licencias -C dist "$base-fuentes.zip" -C ../target/release visor.exe libmpv-2.dll vulkan-1.dll vcruntime140.dll
if ($LASTEXITCODE) {throw 'ZIP portátil'}
if ($Publicar) {
    cargo run --release --locked --example publicar
    if ($LASTEXITCODE) { throw 'No se pudo firmar el paquete' }
}
Get-ChildItem "dist/$base*" -File |ForEach-Object {"$((Get-FileHash $_).Hash)  $($_.Name)"}|Set-Content dist/SHA256-1.12.0.txt -Encoding ascii
