<div align="center">

<img src="https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/marca/visor.svg" width="84" height="84" alt="Logo de RVisor">

# RVisor

[English](README.md) · **Español**

**Visor de fotos y videos para Windows x64**

Abrí una foto, recorré la carpeta con las flechas y reproducí videos en la misma ventana.<br>
Convertí imágenes sin tocar los originales.

**[Descargar instalador](https://github.com/crkstudio/RVisor-1.0.0/releases/download/v1.14.1/Visor-1.14.1-x64.exe)** · **[Descargar ZIP portátil](https://github.com/crkstudio/RVisor-1.0.0/releases/download/v1.14.1/Visor-1.14.1-portatil-x64.zip)**

[Versión 1.14.1](https://github.com/crkstudio/RVisor-1.0.0/releases/tag/v1.14.1) · [Última versión](https://github.com/crkstudio/RVisor-1.0.0/releases/latest) · [Sumas SHA-256](https://github.com/crkstudio/RVisor-1.0.0/releases/download/v1.14.1/SHA256-1.14.1.txt) · [GPL-3.0-or-later](LICENSE)

</div>

![RVisor con el tema Liquid Glass y los controles de zoom sobre un paisaje de montaña](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/visor.webp)

## Primeros pasos

- **Fotos** · Arrastrá un archivo a la ventana o usá **Ctrl + O**. Ampliá con la rueda y pulsá **I** para consultar los datos de la imagen.
- **Video** · Pausá con **Espacio**, avanzá cinco segundos con **Ctrl + →** y guardá un fotograma con **S**.
- **Conversión** · Con **Ctrl + E** podés guardar una copia en PNG, JPG, WebP, BMP o TIFF al 100 %, 50 % o 25 % del tamaño original.

| Inicio y archivos recientes | Conversión de imágenes |
|:---:|:---:|
| [![Inicio de RVisor con accesos para abrir, descargar y convertir](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/inicio.webp)](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/inicio.webp) | [![Selector de formato y tamaño para guardar una copia](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/convertir.webp)](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/convertir.webp) |

[Instalación](#instalación-y-uso) · [Formatos](#formatos) · [Atajos](#controles) · [Compilación](#compilar-desde-el-código-fuente) · [Informar un problema](https://github.com/crkstudio/RVisor-1.0.0/issues/new)

## Instalación y uso

Ejecutá Visor-1.14.1-x64.exe. Se instala para tu usuario en %LOCALAPPDATA%\Programs\VisorRust y crea un acceso en Inicio. Al terminar podés abrir Configuración → Aplicaciones → Aplicaciones predeterminadas y elegir Visor para las extensiones que quieras. El instalador no establece valores UserChoice. Podés desinstalar desde Aplicaciones instaladas.

La edición portátil se usa extrayendo todo el ZIP a una carpeta y ejecutando visor.exe. Mantené las tres DLL al lado del ejecutable. Abrí una foto o video con Ctrl+O, arrastralo a la ventana o ejecutá visor.exe "C:\Fotos\vacaciones 1.jpg". Una segunda apertura reutiliza la ventana de la sesión. Ambas ediciones comparten volumen y registro. La desinstalación conserva las preferencias personales.

Requiere Windows x64 con controlador gráfico compatible con OpenGL de escritorio. Objetivo Windows 10 1809 o posterior y Windows 11. Se probó en Windows 11 Pro 22631, GTX 1650, SSD Kingston SA400S37240G. Los binarios del proyecto no están firmados. Windows podría mostrar un aviso. Compará el SHA-256 con el archivo de sumas adjunto.

## Formatos

JPEG XL, AVIF y RAW se habilitan por defecto. HEIC queda fuera. El panel Datos muestra la información EXIF disponible.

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
| Mostrar u ocultar el HUD | H |
| Datos del archivo | I |
| Acercar | Z |
| Capturar un fotograma | S |
| Repetir video | L |
| Mover a la papelera | Supr |
| Salir de pantalla completa, volver al inicio o cerrar | Esc |

Fotos JPG, JPEG, PNG, BMP, TIF, TIFF, GIF y WebP. Admite GIF y WebP animados. Video MP4, MOV, MKV, AVI y WebM con sonido automático según las pistas y los códecs de libmpv. Los controles desaparecen tras dos segundos de inactividad. El navegador de carpeta usa StrCmpLogicalW por nombre y no replica agrupaciones o filtros de Explorer.

El visor no edita los medios. Los parámetros de mpv desactivan configuraciones externas, scripts de usuario, ytdl, referencias externas y carga automática de subtítulos y audios externos. Se aceptan rutas locales y UNC. No hay telemetría. La búsqueda opcional de actualizaciones y las descargas manuales requieren Internet. El acceso a una carpeta de red requiere conectividad con el servidor. No se auditó el tráfico de bibliotecas de terceros.

## Configuración y conversión

Abrí Configuración con Ctrl+, o con el botón de ajustes en la barra superior. En **General y HUD** elegí el tema, el tiempo de ocultación y la confirmación antes de mover archivos a la papelera. En **Imagen y color** podés ajustar el zoom, las flechas, la resolución y el acento. Pulsá **Guardar cambios** para aplicar las preferencias.

El inicio muestra archivos recientes y el menú RVisor permite volver a abrirlos. El historial guarda hasta seis rutas con datos y miniaturas en %LOCALAPPDATA%\VisorRust\recent.json. Las rutas marcadas con la estrella se guardan en favoritos.json en la misma carpeta.

Ctrl + K o Ctrl + E abre Convertir. Usá la foto abierta o elegí otra. Elegí PNG, JPG, WebP sin pérdida, BMP o TIFF y un tamaño de 100 %, 50 % o 25 %. JPG admite tres calidades y compone la transparencia sobre blanco. Guardar copia requiere un nombre libre. La conversión usa el archivo con orientación EXIF aplicada, independientemente de la rotación de vista o del zoom. Exporta a 8 bits por canal sin metadatos ni perfiles de color y no admite animaciones. Las imágenes grandes requieren RAM temporal adicional. El conversor nunca reemplaza el original.

## Liquid Glass en Windows

Elegí **Configuración → Imagen y color → Estilo → Glass** y guardá los cambios. RVisor adapta el [shader HyperGlass de RustyFiles](https://github.com/gelenmedya/rustyfiles/blob/9f06a995022e3d4cdfbd04bc2d66f9fe2e4b2403/crates/rf-glass/src/glass.hlsl) a GLSL 3.30. La ventana usa el fondo acrílico de Windows. Los menús y las tarjetas son sólidos. El HUD sólo refracta las zonas donde hay una imagen o un video. El shader calcula la refracción del borde, dispersión, desenfoque y reflejos. Se usan superficies opacas si el sistema desactiva la transparencia o la GPU no admite el efecto. Véase [licencia MIT](licencias/RustyFiles.txt).

Abrir al iniciar Windows es opcional y comienza desactivado. El interruptor registra la ruta del ejecutable para tu usuario. Si usás el ZIP portátil, desactivalo antes de mover o borrar la carpeta. En Windows, el botón de configuración abre Aplicaciones predeterminadas. Instalá Visor para que aparezca registrado y confirmá las extensiones en Configuración.

## Accesos del inicio

Con **Convertir archivo** abrís el conversor de Ajustes (Ctrl + E). Con **Descargar archivo** pegá el enlace HTTPS de una publicación pública de TikTok, X/Twitter o Instagram. Elegí Descargar MP4 y una carpeta. Podés abrir el video guardado desde el panel. El descargador nativo de Rust consulta la página o los datos públicos de la publicación y guarda el primer MP4 directo disponible (hasta 2 GiB). Usa una sesión temporal sin acceder a las cuentas del navegador. No interpreta JavaScript, listas HLS ni flujos separados de audio y video. Si el sitio exige iniciar sesión, presenta un desafío o no publica un enlace directo, la descarga puede fallar. El archivo temporal se valida antes de guardar y no se reemplazan archivos existentes. La disponibilidad depende del sitio y puede haber restricciones de acceso. Descargá solo material autorizado.

Si X no responde o sus videos no se pueden descargar, Visor consulta automáticamente api.fxtwitter.com con el ID público de la publicación, sin los parámetros del enlace. El MP4 se obtiene de la red de X. Si se agotan las alternativas, el botón permite reintentar sin mostrar mensajes de error. TikTok e Instagram se consultan directamente.

Los tres enlaces de formatos adicionales abren los servicios externos en el navegador. Visor no les envía el enlace pegado.

## Actualizaciones desde GitHub

Al iniciar y cada cuatro horas, RVisor consulta la última versión estable en GitHub Releases. Si hay una nueva versión, descarga el paquete y valida su tamaño, versión y firma. Espera a que terminen las descargas y conversiones activas, se cierra, instala la actualización y vuelve a abrirse. La edición portátil oficial se actualiza en su propia carpeta y necesita permisos de escritura.

En **Configuración → Actualizaciones** podés desactivar **Actualizar y reiniciar automáticamente**, buscar manualmente o elegir un archivo firmado .visor. Si ya habías desactivado las búsquedas automáticas, se conserva tu preferencia.

Para publicar una nueva versión estable, actualizá Cargo.toml y Cargo.lock, generá el paquete con `cargo xtask empaquetar --firmar` y comprobá la firma con `cargo test --release --bin visor paquete_firmado -- --ignored`. Creá un borrador de GitHub Releases con la etiqueta `vX.Y.Z`, adjuntá `Visor-X.Y.Z-x64.visor`, el instalador, el ZIP portátil, las fuentes y las sumas. Publicá como última versión una vez completadas las cargas. Los forks deben cambiar el repositorio en src/update/github.rs y usar su propia clave de firma.

## Actualizaciones locales

Para pasar de 1.6.0 o anterior a esta versión, cerrá Visor y ejecutá el instalador .exe. El asistente permite crear un acceso directo y conserva las preferencias. En versiones posteriores, desde Configuración → Actualizaciones elegí un archivo .visor de una versión superior. Visor comprueba la firma y la versión antes de habilitar Cerrar Visor e instalar. El asistente instala para tu usuario. En la edición portátil, reemplazá la distribución con el nuevo ZIP si querés mantenerla portátil.

El paquete .visor lleva una firma ECDSA P-256 sobre SHA-256 de la cabecera de producto y versión y del instalador. La firma del paquete es independiente de Authenticode. El instalador .exe no lleva certificado de editor de Windows.

Para mantenimiento, el código de examples/publicar.rs usa la clave de usuario VisorRust.Distribucion.1 del proveedor de software CNG de Windows. Solo la clave pública marca/visor.pub se distribuye. El empaquetado normal no necesita la clave privada. Para publicar paquetes compatibles, usá el mismo perfil y equipo de publicación y agregá --firmar al comando de empaquetado. Sin la clave privada no se pueden emitir actualizaciones para esa instalación. Una distribución independiente necesita iniciar su propia cadena de confianza en un árbol separado sin visor.pub con cargo run --example publicar -- --init. Para regenerar el arte del asistente ejecutá cargo xtask logo.

## Rendimiento y límites

Pasá --benchmark al primer proceso para registrar las aperturas en %LOCALAPPDATA%\VisorRust\visor.log y en la salida redirigida. El registro rota al superar 1 MiB y conserva una copia. El volumen se guarda en volumen.txt. El tiempo interno de fotos llega hasta la solicitud de textura. El de videos llega hasta la recepción de PlaybackRestart. Para medir la presentación visible usamos además un proceso externo que comprueba píxeles del escritorio.

La ventana de cinco fotos incluye la actual y dos por lado. Al llegar a los extremos se completa con fotos del otro lado. Se omiten los videos en la precarga. Cada foto se ajusta a los píxeles físicos del monitor con su orientación, sin ampliar las pequeñas. La caché LRU tiene un límite adicional de 512 MiB para texturas de las vistas y cuadros de animación. El límite excluye buffers temporales del decodificador, el detalle de zoom, el controlador gráfico y el video.

Al ampliar, se ve enseguida la textura disponible. Solo si está reducida, Visor vuelve a leer el archivo para cargar el detalle original hasta el límite de la GPU. Al ajustar o navegar, libera la textura de detalle. El porcentaje usa las dimensiones originales. La decodificación puede generar temporalmente el raster completo incluso al crear la vista de pantalla. Las fotos estáticas no conservan esa copia ni la vista en RAM tras la transferencia. En GIF y WebP animados se conservan los cuadros adicionales para repetir la animación.

Desde la versión 1.6.0 la primera foto estática opaca puede aparecer antes de que se inicialice OpenGL. Se dibuja con GDI en la misma ventana y se comparte el búfer con egui para evitar otra decodificación. La espera inicial por la foto está limitada a 85 ms. Si tarda más o requiere transparencia o animación, se usa la presentación habitual. Los controles quedan disponibles cuando termina de iniciar OpenGL. Con --benchmark se registra la presentación GDI por separado del primer cuadro de egui.

El directorio deps/glutin-winit incluye la versión 0.5.0 de glutin-winit bajo licencia MIT, con una modificación local en src/lib.rs que permite dibujar una vez en la ventana antes de inicializar WGL. Cargo utiliza esa copia mediante [patch.crates-io]. Conservá el directorio al compilar.

Se descartan pedidos obsoletos. Un archivo de imagen puede ocupar hasta 256 MiB, con 64 millones de píxeles y hasta 65536 por eje. Las animaciones se decodifican en memoria, con hasta 4096 cuadros y 256 MiB acumulados. Las imágenes que exceden la textura disponible se reducen. Los archivos dañados pueden mostrar un error y permiten avanzar. Las carpetas se enumeran después de la carga. La sesión se coordina por mutex y named pipe local.

## Compilar desde el código fuente

Usá Rust estable MSVC x64, Visual Studio Build Tools con desarrollo de escritorio C++, Windows SDK, curl.exe y tar.exe con soporte 7z. La preparación obtiene mpv y Vulkan, verifica las sumas y localiza las herramientas de MSVC.

    cargo xtask preparar
    cargo xtask logo
    cargo build --release --locked
    cargo xtask empaquetar

La salida está en dist. El instalador y el desinstalador son programas Rust para Windows por usuario. El paquete incluye la edición portátil, las fuentes y las licencias. El instalador registra los formatos disponibles sin forzar la aplicación predeterminada. Cerrá el visor antes de actualizar. La firma del paquete .visor requiere la clave de distribución original.

Para compilar el visor sin los decodificadores opcionales usá cargo build --release --no-default-features. La distribución estándar activa raw, avif y jxl.

## Pruebas

    cargo test --release --locked
    cargo test --manifest-path tools/Cargo.toml --release --locked
    cargo xtask prueba fotos
    cargo xtask prueba nuevos
    cargo xtask prueba instancia
    cargo xtask prueba rutas
    cargo xtask prueba temas
    cargo xtask prueba hud
    cargo xtask prueba glass
    cargo xtask clips
    cargo xtask prueba formatos
    cargo xtask prueba video
    cargo xtask prueba alternar

Las pruebas de ventana usan un perfil temporal y necesitan un escritorio visible. Las capturas se escriben en target. Para generar clips de prueba se requiere FFmpeg en PATH. Los DNG sintéticos se regeneran con cargo xtask dng. Para comparar ejecutables usá cargo xtask prueba apertura, memoria o frio seguido de las rutas.

## Licencia

Copyright © 2026 crkstudio. El código original de Visor se distribuye bajo la [Licencia Pública General de GNU](LICENSE), versión 3 o cualquier versión posterior, sin garantía. Los componentes de terceros mantienen sus propias licencias. Consultá la carpeta [licencias](licencias) y los avisos de cada componente.

## Componentes y licencias


- libmpv-2.dll proviene de https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210, paquete mpv-dev-x86_64-20261210-git-afd386480c.7z. SHA-256 publicado y verificado del paquete 9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5. SHA-256 de la DLL 0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a.
- mpv v0.42.0-269-gafd386480, https://github.com/mpv-player/mpv/tree/afd386480c. FFmpeg N-129782-ga08586ab6, https://github.com/FFmpeg/FFmpeg/tree/a08586ab6. La configuración no declara -Dgpl=false. Se trata este binario como GPLv2+. Consultá licencias/mpv-Copyright.txt y los textos GPL y LGPL adjuntos. Las fuentes de terceros se obtienen por separado. [Fuentes de mpv](https://github.com/mpv-player/mpv/archive/afd386480c.tar.gz), [fuentes de FFmpeg](https://github.com/FFmpeg/FFmpeg/archive/a08586ab6.tar.gz), [recetas de compilación y dependencias](https://github.com/shinchiro/mpv-winbuild-cmake/tree/20261210) y [registro de compilación](https://github.com/shinchiro/mpv-winbuild-cmake/actions/runs/48435676886). Cargo.lock fija las demás dependencias de Rust. Se pueden descargar con `cargo vendor --locked`.
- Los bindings libmpv2 y libmpv2-sys declaran LGPL-2.1. El archivo licencias/Rust.txt reúne versiones, enlaces, licencias y avisos de crates del proyecto.
- La DLL de mpv requiere el cargador vulkan-1.dll incluso al dibujar con OpenGL. Se incluye el cargador de LunarG VulkanRT x64 1.4.370.0 con su licencia. Se incluye vcruntime140.dll del redistribuible oficial de MSVC bajo los términos de Microsoft Visual Studio.
