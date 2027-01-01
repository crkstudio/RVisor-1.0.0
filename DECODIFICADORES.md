# Decodificadores de RVisor

## Arquitectura

El hilo de carga identifica fotos por su firma y por las estructuras del contenedor. El selector de archivos, la enumeración de carpeta y el pipe conservan una lista de extensiones admitidas. Al abrir una ruta admitida, el contenido determina el decodificador. Una foto PNG con nombre .jpg sigue siendo PNG. Se inspeccionan también las marcas de los contenedores de video. HEIC sigue fuera.

El registro de src/photo.rs delega en el trait Decoder mediante accepts y decode. Common adapta BMP, TIFF, ICO, TGA, DDS, QOI, Farbfeld, HDR, OpenEXR y la familia PNM a image. Para TGA se usa la extensión si falta una firma reconocible. El adaptador SVG usa resvg y las fuentes del sistema. Admite imágenes incrustadas y desactiva las referencias a archivos externos. Cada módulo opcional tiene su propio adaptador. Los resultados incluyen tamaño original, formato y campos EXIF de cámara y fecha cuando se encuentran. El panel Datos muestra los metadatos disponibles.

Para JPEG grandes, zune-jpeg puede reconstruir la vista a 1/8, 1/4, 3/8 o 1/2 de cada dimensión. Se elige la menor escala que cubre la vista teniendo en cuenta la orientación EXIF. Cuando ninguna alcanza o el decodificador no admite la reducción, se usa la resolución completa. Para PNG RGBA estáticos sin giro ni reducción, zune-png escribe directamente en el búfer de egui.

GIF y WebP usan los decodificadores de image. El portapapeles pide el primer cuadro. Para exportar a un formato estático, detectar un segundo cuadro basta para avisar que se perdería la animación. El visor y la exportación a GIF solicitan la secuencia completa dentro de los límites. La caché de fotos vecinas solo guarda texturas de imágenes estáticas.

Para RAW se intentan la vista previa, la imagen incrustada y la miniatura que exponga rawler. El visor envía la primera disponible, reserva una pasada de interfaz para presentarla y desarrolla el sensor en segundo plano. Si falla el revelado conserva la vista previa. Sin vista previa intenta revelar directamente. Un acierto de caché puede entregar el resultado completo de inmediato. El revelado es una interpretación de rawler y no incluye los perfiles de color propietarios de las cámaras.

El límite de 64 MP se aplica a las dimensiones admitidas. Hay controles adicionales sobre cabeceras, planos AV1, datos de entrada y animaciones. No constituyen un límite absoluto de memoria del proceso. Los códecs pueden hacer asignaciones internas antes de devolver dimensiones, especialmente en RAW. Los errores Rust recuperables y el desenrollado de panic se manejan en el hilo de carga. No se pueden recuperar todos los abortos de proceso o fallos de memoria.

## Dependencias verificadas

| Crate | Versión | Ficha actualizada | Licencia declarada | API o papel |
|---|---|---|---|---|
| image | 0.25.10 | 2026-03-10 | MIT o Apache-2.0 | ImageReader, AnimationDecoder, DynamicImage |
| zune-core | 0.5.6 | 2026-12-23 | MIT, Apache-2.0 o Zlib | ZCursor y DecoderOptions |
| zune-jpeg | 0.5.19 | 2026-12-23 | MIT, Apache-2.0 o Zlib | JpegDecoder y decode_headers |
| zune-png | 0.5.4 | 2026-12-23 | MIT, Apache-2.0 o Zlib | PngDecoder y decode_raw |
| kamadak-exif | 0.6.2 | 2026-11-05 | BSD-2-Clause | Reader, Orientation, Model y DateTimeOriginal |
| jxl-oxide | 0.12.6 | 2026-05-29 | MIT o Apache-2.0 | integration::JxlDecoder |
| rav1d | 1.1.0 | 2025-05-07 | BSD-2-Clause | API dav1d_* implementada en Rust |
| avif-parse | 2.1.0 | 2026-03-27 | MPL-2.0 | AvifData, ítems de color y alfa |
| rawler | 0.8.0 | 2026-08-30 | LGPL-2.1 | RawSource, get_decoder, RawDevelop |

rav1d es la publicación estable más antigua del conjunto. Su repositorio recibió actividad reciente. No se usa el decodificador C dav1d. Se desactivaron las características por defecto de rav1d y se habilitaron bitdepth_8 y bitdepth_16. Los auxiliares de compilación cc y nasm-rs aparecen en el árbol de Cargo, aunque la rama de ensamblador está desactivada. No se activa lcms2. Las optimizaciones SIMD de Rust usan intrínsecos. No se sustituyeron libmpv ni el audio. Los archivos de prueba se crearon con herramientas externas, entre ellas FFmpeg, Pillow, pillow-jxl-plugin y tifffile. No se requieren para ejecutar el visor.

## Distribución, modificaciones y licencias

El ejecutable enlaza estáticamente rawler. LGPL 2.1 permite usarlo en un programa con otra licencia si se cumplen sus condiciones. El uso privado no exige publicar el proyecto. Si se entregan binarios a terceros hay que facilitar los avisos y la licencia, el código fuente correspondiente de la biblioteca con las modificaciones que se distribuyan y una vía efectiva para modificarla y volver a enlazar el programa. También se deben permitir los cambios para uso propio y la ingeniería inversa necesaria para depurar esas modificaciones. No basta con citar el nombre de la biblioteca.

El paquete incluye la licencia en licencias/rawler.txt, el archivo fuente original de crates.io en licencias/rawler-0.8.0.crate y el proyecto del visor con instrucciones de compilación. Se puede probar una versión modificada de la misma biblioteca desde la raíz del proyecto extraído, después de preparar el entorno como se indica en README.md.

    New-Item -ItemType Directory -Force local
    tar -xzf licencias/rawler-0.8.0.crate -C local
    cargo build --release --config 'patch.crates-io.rawler.path="local/rawler-0.8.0"'

avif-parse se redistribuye sin cambios junto con licencias/avif-parse.txt y su archivo .crate. MPL 2.0 mantiene los archivos cubiertos bajo sus condiciones. rav1d conserva los avisos BSD en licencias/rav1d.txt. Los .crate son archivos tar.gz. Estas observaciones son específicas de los códecs. El binario incluye también libmpv, cuyo régimen GPL se explica en el README. Antes de distribuir fuera del proyecto hay que revisar las obligaciones de todo el conjunto. No se adjunta el árbol completo de fuentes de mpv y sus dependencias.

Referencias de licencia

- https://spdx.org/licenses/LGPL-2.1-only.html, especialmente secciones 5 y 6
- https://www.mozilla.org/en-US/MPL/2.0/FAQ/
- https://crates.io/crates/rawler/0.8.0
- https://crates.io/crates/avif-parse/2.1.0
- https://crates.io/crates/rav1d/1.1.0
