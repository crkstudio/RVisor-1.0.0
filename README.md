# RVisor 1.0.0 · Visor para Windows x64

Visor 1.11.0 permite abrir fotos y videos, convertir imágenes y descargar videos de publicaciones públicas.

[Descargar la última versión](https://github.com/crkstudio/RVisor-1.0.0/releases/latest) · [Historial de versiones](https://github.com/crkstudio/RVisor-1.0.0/releases)

## Licencia

Copyright © 2026 crkstudio. El código original de Visor se distribuye bajo la [Licencia Pública General de GNU](LICENSE), versión 3 o cualquier versión posterior, sin garantía. Los componentes de terceros mantienen sus propias licencias. Consultá la carpeta [licencias](licencias) y los avisos de cada componente.

## Accesos del inicio

Con **Convertir imágenes** abrís el conversor de Ajustes (Ctrl + E). Con **Descargar video** pegá el enlace HTTPS de una publicación pública de TikTok, X/Twitter o Instagram. Elegí Descargar MP4 y una carpeta. Podés abrir el video guardado desde el panel. El descargador nativo de Rust consulta la página o los datos públicos de la publicación y guarda el primer MP4 directo disponible (hasta 2 GiB). Usa una sesión temporal sin acceder a las cuentas del navegador. No interpreta JavaScript, listas HLS ni flujos separados de audio y video. Si el sitio exige iniciar sesión, presenta un desafío o no publica un enlace directo, la descarga puede fallar. El archivo temporal se valida antes de guardar y no se reemplazan archivos existentes. La disponibilidad depende del sitio y puede haber restricciones de acceso. Descargá solo material autorizado.

Si X no responde o sus videos no se pueden descargar, Visor consulta automáticamente api.fxtwitter.com con el ID público de la publicación, sin los parámetros del enlace. El MP4 se obtiene de la red de X. Si se agotan las alternativas, el botón permite reintentar sin mostrar mensajes de error. TikTok e Instagram se consultan directamente.

Los tres enlaces de formatos adicionales abren los servicios externos en el navegador. Visor no les envía el enlace pegado.

## Instalación y uso

Ejecutá Visor-1.11.0-x64.exe. Se instala para tu usuario en %LOCALAPPDATA%\Programs\VisorRust y crea un acceso en Inicio. Al terminar podés abrir Configuración → Aplicaciones → Aplicaciones predeterminadas y elegir Visor para las extensiones que quieras. El instalador no establece valores UserChoice. Podés desinstalar desde Aplicaciones instaladas.

La edición portátil se usa extrayendo todo el ZIP a una carpeta y ejecutando visor.exe. Mantené las tres DLL al lado del ejecutable. Abrí una foto o video con Ctrl+O, arrastralo a la ventana o ejecutá visor.exe "C:\Fotos\vacaciones 1.jpg". Una segunda apertura reutiliza la ventana de la sesión. Ambas ediciones comparten volumen y registro. La desinstalación elimina esas preferencias.

Requiere Windows x64 con controlador gráfico compatible con OpenGL de escritorio. Objetivo Windows 10 1809 o posterior y Windows 11. Se probó en Windows 11 Pro 22631, GTX 1650, SSD Kingston SA400S37240G. Los binarios del proyecto no están firmados. Windows podría mostrar un aviso. Compará el SHA-256 con el archivo de sumas adjunto.

## Ajustes y conversión en Visor 1.7

Abrí Ajustes con Ctrl + , o el engranaje. En Controles elegís cuánto tiempo permanecen visibles las barras, la sensibilidad de la rueda, las flechas, el salto de video y el paso del volumen. En Apariencia podés ocultar la resolución. Se guardan en controles.txt. El diseño toma como referencia la [galería de egui](https://github.com/emilk/egui/blob/main/crates/egui_demo_lib/src/demo/widget_gallery.rs) y el [catálogo de GPUI Kit](https://github.com/longbridge/gpui-kit). Los componentes están escritos para egui y no requieren GPUI.

Ctrl + E abre Convertir. Usá la foto abierta o elegí otra. Elegí PNG, JPG, WebP sin pérdida, BMP o TIFF y un tamaño de 100 %, 50 % o 25 %. JPG admite tres calidades y compone la transparencia sobre blanco. Guardar copia requiere un nombre libre. La conversión usa el archivo con orientación EXIF aplicada, independientemente de la rotación de vista o del zoom. Exporta a 8 bits por canal sin metadatos ni perfiles de color y no admite animaciones. Las imágenes grandes requieren RAM temporal adicional. El conversor nunca reemplaza el original.

## Actualizaciones desde GitHub

Desde Visor 1.11.0, al iniciar el proceso se consulta en segundo plano la última versión estable publicada en este repositorio. La consulta no envía nombres de archivos ni requiere una cuenta de GitHub. Si no hay conexión, el visor sigue funcionando sin mostrar avisos. Cuando hay una versión nueva, aparece un botón en el inicio y un indicador en el engranaje al visualizar archivos.

En **Ajustes → Actualizar** podés desactivar **Buscar al iniciar** o elegir **Buscar ahora**. Para actualizar, pulsá **Descargar Visor** y, una vez verificada la firma, **Cerrar Visor e instalar**. La aplicación nunca instala en segundo plano. Si usás la edición portátil, descargá el nuevo ZIP para mantener ese formato.

Para publicar una nueva versión estable, actualizá los números en Cargo.toml, visor.iss y empaquetar.ps1, generá el paquete con `./empaquetar.ps1 -Publicar` y comprobá la firma con `cargo test --release --bin visor paquete_firmado -- --ignored`. Creá un borrador de GitHub Releases con la etiqueta `vX.Y.Z`, adjuntá `Visor-X.Y.Z-x64.visor`, el instalador, el ZIP portátil, las fuentes y las sumas. Publicá como última versión una vez completadas las cargas. Los forks deben cambiar el repositorio en src/update/github.rs y usar su propia clave de firma.

## Actualizaciones locales

Para pasar de 1.6.0 o anterior a esta versión, cerrá Visor y ejecutá el instalador .exe. El asistente permite crear un acceso directo y conserva las preferencias. En versiones posteriores, desde Ajustes → Actualizar elegí un archivo .visor de una versión superior. Visor comprueba la firma y la versión antes de habilitar Cerrar Visor e instalar. El asistente instala para tu usuario. En la edición portátil, reemplazá la distribución con el nuevo ZIP si querés mantenerla portátil.

El paquete .visor lleva una firma ECDSA P-256 sobre SHA-256 de la cabecera de producto y versión y del instalador. La firma del paquete es independiente de Authenticode. El instalador .exe no lleva certificado de editor de Windows.

Para mantenimiento, el código de examples/publicar.rs usa la clave de usuario VisorRust.Distribucion.1 del proveedor de software CNG de Windows. Solo la clave pública marca/visor.pub se distribuye. El empaquetado normal no necesita la clave privada. Para publicar paquetes compatibles, usá el mismo perfil y equipo de publicación y agregá -Publicar al comando de empaquetado. Sin la clave privada no se pueden emitir actualizaciones para esa instalación. Una distribución independiente necesita iniciar su propia cadena de confianza en un árbol separado sin visor.pub con cargo run --example publicar -- --init. Para regenerar el arte del asistente ejecutá cargo run --example identidad.

## Liquid Glass en Windows

En Ajustes → Apariencia → Liquid Glass, el visor usa la textura desenfocada para el interior y otra con más detalle para refractar el borde. La luz responde al puntero y los botones tienen un relieve al pulsarlos. Una muestra de 64 puntos de la foto orienta el contraste. En videos se usa un acabado oscuro para evitar destellos entre escenas.

La referencia [liquid-glass](https://docs.rs/liquid-glass/latest/liquid_glass/) solo ofrece las vistas nativas de AppKit en macOS. La implementación para Windows usa Rust, egui y OpenGL. Al desactivar la transparencia de Windows o activar el alto contraste se usan paneles opacos. Se vuelve a consultar la preferencia al recuperar el foco y al abrir Ajustes.

Para actualizar a 1.11.0 usá el instalador .exe. Para una instalación nueva usá el .exe.

## Apariencia

Tocá el engranaje de la esquina superior derecha en la pantalla vacía o el extremo derecho de la barra superior sobre fotos y videos. Elegí Blanco, Negro, Liquid Glass o Rosa y uno de los siete acentos. Liquid Glass desenfoca en la GPU la foto o el video bajo el panel y los controles. Los bordes refractan la imagen y reflejan luz. El efecto se activa después de mostrar el contenido y se suspende al ocultar los controles. Si la GPU no admite el filtro se conserva el fondo translúcido. La selección se guarda en tema.txt y acento.txt. Para cerrar el panel usá Esc, la cruz o un clic fuera.

Abrir al iniciar Windows es opcional y comienza desactivado. El interruptor registra la ruta del ejecutable para tu usuario. Si usás el ZIP portátil, desactivalo antes de mover o borrar la carpeta. En Windows, el botón de configuración abre Aplicaciones predeterminadas. Instalá Visor para que aparezca registrado y confirmá las extensiones en Configuración.

## Novedades de la versión 1.1

JPEG XL, AVIF y RAW se habilitan por defecto. HEIC queda fuera. La lectura de fotos se selecciona por el contenido entre las rutas admitidas. El HUD se muestra al mover el puntero y empieza a desvanecerse tras dos segundos. Usá las flechas laterales para navegar y el punto de color junto al nombre para alternar entre siete acentos. La elección queda en acento.txt, junto al volumen. Al pasar por el nombre se muestran modelo y fecha EXIF si están disponibles. En la barra de fotos, el porcentaje muestra el zoom y permite volver al tamaño real. En la de video, el porcentaje activa o quita el silencio y la barra contigua ajusta el volumen.

El instalador de esta versión ofrece las extensiones .jxl, .avif, .dng, .arw, .nef, .nrw, .cr2, .cr3, .crw, .raf, .rw2, .orf, .pef, .srw, .rwl y .raw además de las anteriores. El soporte RAW depende de las firmas, de la cámara y de rawler. Ver DECODIFICADORES.md para resultados, límites y licencias.

## Controles

| Acción | Teclas o gesto |
|---|---|
| Anterior y siguiente | ← y → en orden natural por nombre |
| Abrir | Ctrl+O o soltar un archivo |
| Pausa y reproducción | Espacio |
| Retroceder o adelantar 5 s | Ctrl+← y Ctrl+→ |
| Volumen, silencio | ↑, ↓ y M |
| Zoom y desplazamiento | Rueda sobre el contenido y arrastre |
| Ajustar, tamaño real | 0 y 1 |
| Girar la vista sin modificar el archivo | R |
| Pantalla completa | F o doble clic |
| Salir de pantalla completa o cerrar | Esc |

Fotos JPG, JPEG, PNG, BMP, TIF, TIFF, GIF y WebP. Admite GIF y WebP animados. Video MP4, MOV, MKV, AVI y WebM con sonido automático según las pistas y los códecs de libmpv. Los controles desaparecen tras dos segundos de inactividad. El navegador de carpeta usa StrCmpLogicalW por nombre y no replica agrupaciones o filtros de Explorer.

El visor no edita los medios. Los parámetros de mpv desactivan configuraciones externas, scripts de usuario, ytdl, referencias externas y carga automática de subtítulos y audios externos. Se aceptan rutas locales y UNC. No hay telemetría. La búsqueda opcional de actualizaciones y las descargas manuales requieren Internet. El acceso a una carpeta de red requiere conectividad con el servidor. No se auditó el tráfico de bibliotecas de terceros.

## Rendimiento y límites

Pasá --benchmark al primer proceso para registrar las aperturas en %LOCALAPPDATA%\VisorRust\visor.log y en la salida redirigida. El registro rota al superar 1 MiB y conserva una copia. El volumen se guarda en volumen.txt. El tiempo interno de fotos llega hasta la solicitud de textura. El de videos llega hasta la recepción de PlaybackRestart. Para medir la presentación visible usamos además un proceso externo que comprueba píxeles del escritorio.

En una prueba histórica de release con archivos sintéticos, el JPEG de 4000 x 3000 apareció en 264 ms y la segunda foto precargada en 16 ms. El primer cuadro de cinco videos 1080p apareció en 378 a 424 ms, con nvdec para H.264 y VP9 y salida WASAPI. Se usó un proceso nuevo por video. No se vació la caché de Windows. La carga de libmpv se aplaza hasta el primer video. En una compilación intermedia una prueba de cambio de foto a video excedió los 4 s del sondeo. En la última prueba se completaron los tres cambios en 206, 72 y 124 ms. No se garantiza el arranque en frío. Los tiempos varían según el contenido y el equipo.

La ventana de cinco fotos incluye la actual y dos por lado. Al llegar a los extremos se completa con fotos del otro lado. Se omiten los videos en la precarga. Cada foto se ajusta a los píxeles físicos del monitor con su orientación, sin ampliar las pequeñas. La caché LRU tiene un límite adicional de 512 MiB para texturas de las vistas y cuadros de animación. El límite excluye buffers temporales del decodificador, el detalle de zoom, el controlador gráfico y el video.

Al ampliar, se ve enseguida la textura disponible. Solo si está reducida, Visor vuelve a leer el archivo para cargar el detalle original hasta el límite de la GPU. Al ajustar o navegar, libera la textura de detalle. El porcentaje usa las dimensiones originales. La decodificación puede generar temporalmente el raster completo incluso al crear la vista de pantalla. Las fotos estáticas no conservan esa copia ni la vista en RAM tras la transferencia. En GIF y WebP animados se conservan los cuadros adicionales para repetir la animación.

Desde la versión 1.6.0 la primera foto estática opaca puede aparecer antes de que se inicialice OpenGL. Se dibuja con GDI en la misma ventana y se comparte el búfer con egui para evitar otra decodificación. La espera inicial por la foto está limitada a 85 ms. Si tarda más o requiere transparencia o animación, se usa la presentación habitual. Los controles quedan disponibles cuando termina de iniciar OpenGL. Con --benchmark se registra la presentación GDI por separado del primer cuadro de egui. Consultá medidas/frio.md en el ZIP de fuentes para reproducir la comparación con 1.5.0.

El directorio deps/glutin-winit incluye la versión 0.5.0 de glutin-winit bajo licencia MIT, con una modificación local en src/lib.rs que permite dibujar una vez en la ventana antes de inicializar WGL. Cargo utiliza esa copia mediante [patch.crates-io]. Conservá el directorio al compilar.

Se descartan pedidos obsoletos. Un archivo de imagen puede ocupar hasta 256 MiB, con 64 millones de píxeles y hasta 65536 por eje. Las animaciones se decodifican en memoria, con hasta 4096 cuadros y 256 MiB acumulados. Las imágenes que exceden la textura disponible se reducen. Los archivos dañados pueden mostrar un error y permiten avanzar. Las carpetas se enumeran después de la carga. La sesión se coordina por mutex y named pipe local.

## Compilar desde el código fuente

Usá una carpeta con permisos de escritura, PowerShell 7, tar compatible con 7z, Rust estable mediante rustup, Visual Studio o Build Tools con la carga Desarrollo para el escritorio con C++, redistribuibles x64 y SDK de Windows 10/11. Para generar el instalador instalá Inno Setup 7 con el idioma español. La preparación sí requiere internet. Si tar no extrae 7z, extraé libmpv-2.dll del archivo vendor\mpv.7z con 7-Zip en vendor y repetí el script.

    rustup toolchain install stable-x86_64-pc-windows-msvc --component rustfmt --component clippy
    rustup override set stable-x86_64-pc-windows-msvc
    .\preparar.ps1
    cargo fmt --check
    cargo clippy -- -D warnings
    cargo test
    cargo build --release --locked
    .\target\release\visor.exe
    .\licencias.ps1
    .\empaquetar.ps1 -ISCC "ISCC.exe"

Para compilar sin formatos opcionales usá cargo build --release --no-default-features. Para elegirlos de forma individual usá por ejemplo cargo build --release --no-default-features --features jxl,avif. Las características son jxl, avif y raw. rawler usa internamente jxl-oxide aun si se desactiva la apertura independiente de .jxl. El script de paquetes compila la versión completa. Para un instalador personalizado compilá las características deseadas y usá las opciones de ISCC /DSinjxl, /DSinavif o /DSinraw según corresponda, con el ZIP de fuentes ya generado.

Si ISCC.exe no está en PATH, usá su ruta completa. La salida queda en dist. El script de preparación verifica hash, genera mpv.lib con dumpbin y lib.exe y localiza rc.exe. build.rs genera el icono. Los binarios publicados se compilaron con rustc 1.101.0 estable, edition 2024 y MSVC x64. Cargo.lock fija las dependencias. Se consultaron versiones del registro y se comprobó el enlace en Windows 11. eframe 0.38.1 requiere Rust 1.95, windows-sys 0.101.0 requiere 1.85, anyhow 1.0.105 requiere 1.68, image 0.25.10 requiere 1.88, zune-jpeg 0.5.19 requiere 1.77.1, kamadak-exif 0.6.2 requiere 1.60 y rfd 0.18.0 requiere 1.92. libmpv2 7.0.1 y libmpv2-sys 4.0.1 no declaran MSRV. La API nativa probada es 2.7. Se usa windows-sys para las llamadas directas de Win32.

## Pruebas

Las pruebas de Cargo cubren argumentos, orden natural, validación del pipe, caché y medios corruptos. Para las pruebas visuales se necesita Python 3.13, Pillow y pywin32. Cerrá Visor antes de correrlas. Usá un escritorio visible sin ventanas que tapen la prueba. En la raíz del proyecto ejecutá lo siguiente.

    python -m pip install pillow pywin32
    python -X utf8 tests/fotos.py
    python -X utf8 tests/nuevos.py
    python -X utf8 tests/instancia.py
    python -X utf8 tests/rutas.py
    .\tests\clips.ps1
    python -X utf8 tests/formatos.py
    python -X utf8 tests/video.py
    python -X utf8 tests/alternar.py

clips.ps1 requiere FFmpeg con libx264 y libvpx-vp9 en PATH. El material se genera en vendor. El directorio prototipo conserva la comparación A/B inicial. La aplicación final usa A. Para replicar el prototipo, preparalo en su propia carpeta y generá su clip como indica su README.

Se probaron la ruta local de 300 caracteres con tildes y ñ, EXIF, rotación, pantalla completa, reutilización de ventana, animaciones, los cinco contenedores y navegación después de un archivo dañado. Quedan sin verificar Windows 10, Intel y AMD, red UNC real, cambios de monitor con distinto DPI, percepción del audio en altavoces, todos los atajos en todas las combinaciones, archivos adversarios y uso prolongado.

## Componentes y licencias


- libmpv-2.dll proviene de https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210, paquete mpv-dev-x86_64-20261210-git-afd386480c.7z. SHA-256 publicado y verificado del paquete 9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5. SHA-256 de la DLL 0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a.
- mpv v0.42.0-269-gafd386480, https://github.com/mpv-player/mpv/tree/afd386480c. FFmpeg N-129782-ga08586ab6, https://github.com/FFmpeg/FFmpeg/tree/a08586ab6. La configuración no declara -Dgpl=false. Se trata este binario como GPLv2+. Consultá licencias/mpv-Copyright.txt y los textos GPL y LGPL adjuntos. Las fuentes de terceros se obtienen por separado. [Fuentes de mpv](https://github.com/mpv-player/mpv/archive/afd386480c.tar.gz), [fuentes de FFmpeg](https://github.com/FFmpeg/FFmpeg/archive/a08586ab6.tar.gz), [recetas de compilación y dependencias](https://github.com/shinchiro/mpv-winbuild-cmake/tree/20261210) y [registro de compilación](https://github.com/shinchiro/mpv-winbuild-cmake/actions/runs/48435676886). Cargo.lock fija las demás dependencias de Rust. Se pueden descargar con `cargo vendor --locked`.
- Los bindings libmpv2 y libmpv2-sys declaran LGPL-2.1. El archivo licencias/Rust.txt reúne versiones, enlaces, licencias y avisos de crates del proyecto.
- La DLL de mpv requiere el cargador vulkan-1.dll incluso al dibujar con OpenGL. Se incluye el cargador de LunarG VulkanRT x64 1.4.370.0 con su licencia. Se incluye vcruntime140.dll del redistribuible oficial de MSVC bajo los términos de Microsoft Visual Studio. El instalador fue creado con Inno Setup de Jordan Russell y Martijn Laan.


