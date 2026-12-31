# Visor para Windows · etapa 1

Prototipo de comparación de video. Se ejecuta desde su carpeta, sin instalar ni cambiar asociaciones. Requiere un video local como argumento. El botón violeta central es un control de prueba. Espacio alterna la pausa y Esc cierra la ventana. El modo predeterminado del prototipo es A.

## Compilar desde cero

Usar una carpeta con permisos de escritura. Instalar Rust estable con rustup, Visual Studio Build Tools con desarrollo de escritorio en C++, herramientas MSVC x64 y SDK de Windows. Usar vswhere y tar con soporte 7z. Si tar no admite 7z, extraer libmpv-2.dll del paquete en vendor con 7-Zip y repetir la preparación. El script verifica ambos hashes antes de generar mpv.lib con dumpbin y lib.exe. Se necesita red para descargar dependencias durante la preparación.

```text
rustup toolchain install stable-x86_64-pc-windows-msvc --component rustfmt --component clippy
rustup override set stable-x86_64-pc-windows-msvc
cargo xtask preparar --prototipo
cargo build --release --locked
cargo fmt --check
cargo clippy -- -D warnings
cargo test
.\target\release\visor.exe --gl --benchmark "C:\Videos\ejemplo.mp4"
.\target\release\visor.exe --wid --benchmark "C:\Videos\ejemplo.mp4"
```

Conservar libmpv-2.dll junto a visor.exe. La ventana muestra el evento PlaybackRestart desde el inicio de main, hwdec-current, salida y resolución. Con --benchmark también se escribe en stdout si se redirige. El dato de la barra de título no mide presentación en pantalla.

## Repetir la medición

Se usó FFmpeg 7.1 con libx264. El clip generado localmente ya está en vendor. Para regenerarlo en un proyecto nuevo, con ffmpeg en PATH, ejecutar desde la raíz.

```text
Ejecutar las mediciones desde la raíz del repositorio principal.
ffmpeg -n -f lavfi -i 'testsrc2=size=1920x1080:rate=30' -vf 'drawbox=x=0:y=0:w=iw:h=ih:color=0x12dfaf:t=50,drawbox=x=350:y=300:w=300:h=480:color=0x12dfaf:t=fill' -t 8 -preset ultrafast -c:v libx264 -pix_fmt yuv420p 'vendor/prueba ñ.mp4'
cargo xtask prueba prototipo gl wid
cargo xtask prueba prototipo
```

Dejar el escritorio desbloqueado, con espacio libre para la ventana y sin usar el mouse. El script mueve y restaura el puntero para probar el botón mediante mensajes de Windows. Usa un proceso nuevo por apertura. Cronometra desde antes de Popen hasta detectar dos marcas turquesas mediante GetPixel en el escritorio. Es una aproximación al primer cuadro visible que incluye lanzamiento, composición y demora de sondeo. El clip de ocho segundos no tiene audio.

## Resultados en release

Windows 11 Pro 22631 x64, SSD Kingston SA400S37240G, GTX 1650, controlador 32.0.16.2147. Rust 1.101.0 estable, edition 2024. Misma ventana eframe con Glow para ambos modos. A usa la API render en el framebuffer de egui. B pasa el HWND a mpv con wid y vo=gpu. Ambos usan hwdec=auto-safe. Las aperturas se alternaron en orden ABBA tres veces después de las pruebas iniciales. Ver [datos crudos](resultados.txt).

| Métrica | A · OpenGL | B · wid |
|---|---:|---:|
| Primer cuadro, mediana de 6 | 362,5 ms | 571 ms |
| Mínimo a máximo | 351 a 372 ms | 562 a 608 ms |
| hwdec-current durante la reproducción | nvdec 6/6 | d3d11va 6/6 |
| Botón egui visible | 6/6 | 0/6 |
| Pausa y reanudación por botón | 6/6 | Oculto, sin probar clic |
| Tamaño correcto | 18/18 | 18/18 |
| Mediana del cambio de tamaño | 128,5 ms | 55,5 ms |

Cada fila del registro incluye modo, milisegundos hasta las marcas, visibilidad y RGB del botón, tiempos de tres cambios de tamaño en ms, resultado del botón y título. Los tamaños fueron 640×480, 960×540 y 720×405. Se comprobaron bordes, marca interior y banda negra en 4:3. El sondeo comienza a los 30 ms. Los tiempos incluyen la llamada a SetWindowPos y el muestreo. La prueba no mide fluidez al arrastrar continuamente. En A se probaron los clics antes del cambio de tamaño y en B se omitieron porque el control estaba tapado.

En el primer ensayo exploratorio se observaron 1405 ms para A y 929 ms para B, en ese orden. No se reinició Windows ni se vaciaron cachés entre modos. No se puede certificar el objetivo de arranque en frío. hwdec-current identifica el decodificador activo según mpv, sin medir utilización de GPU. No se midieron memoria, CPU ni estabilidad prolongada.

Recomendación provisional: A por su menor mediana y la posibilidad de dibujar controles directamente. B se redimensionó más rápido y requeriría otra capa para superponer controles. Antes de consolidar A, repetir en frío y en Intel y AMD, comprobar Windows 10 1809, audio, otros contenedores y equipos con OpenGL limitado.

## Dependencias y procedencia

Se consultaron las versiones de crates.io con cargo info y se comprobó la compilación x64 MSVC con Cargo.lock. eframe 0.38.1 requiere Rust 1.95, windows 0.101.0 requiere 1.85, anyhow 1.0.105 requiere 1.68 y raw-window-handle 0.6.2 requiere 1.64. libmpv2 7.0.1 y libmpv2-sys 4.0.1 no publican MSRV. Se probó el enlace con libmpv API 2.7. El módulo render usa los bindings sys para mantener los callbacks vivos hasta liberar el contexto. La carga del archivo y los eventos se procesan en un hilo separado. No se ha validado la compatibilidad mínima de todo el conjunto en Windows 10.

- [Paquete x64 estándar de shinchiro](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210), mpv-dev-x86_64-20261210-git-afd386480c.7z. SHA-256 comprobado contra el digest de GitHub, 9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5.
- libmpv-2.dll extraída, SHA-256 calculado localmente 0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a. mpv v0.42.0-269-gafd386480, FFmpeg N-129782-ga08586ab6.
- [Licencias de mpv](https://github.com/mpv-player/mpv/blob/afd386480c/Copyright). La configuración consultada no incluye -Dgpl=false. Tratar el binario como GPLv2+ y revisar los componentes integrados antes de distribuir. libmpv2 y libmpv2-sys declaran LGPL-2.1. eframe, windows y anyhow ofrecen MIT o Apache-2.0. raw-window-handle también ofrece Zlib. Queda pendiente reunir licencias, avisos y fuentes correspondientes para el instalador.

## Alcance

Usar solo clips locales de confianza. Se desactivan configuración externa, scripts automáticos, ytdl, referencias y búsqueda de pistas externas. No se ha auditado el aislamiento de red. Los tests cubren argumentos, rutas Unicode y UNC a nivel de análisis, y la respuesta de mpv a un MP4 truncado. Se reprodujo una ruta local con espacio y ñ. No se probó acceso real a recursos UNC ni rutas largas.

Faltan fotos, orden natural, navegación, instancia única, controles definitivos, caché, precarga, persistencia, registro rotativo, asociaciones e instalador. Las dependencias de imágenes se evaluarán antes de la etapa 2.


