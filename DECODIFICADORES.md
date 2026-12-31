# Decodificadores y mediciones de Visor 1.1

## Arquitectura

El hilo de carga identifica fotos por su firma y por las estructuras del contenedor. El selector de archivos, la enumeración de carpeta y el pipe conservan una lista de extensiones admitidas. Al abrir una ruta admitida, el contenido determina el decodificador. Una foto PNG con nombre .jpg sigue siendo PNG. Se inspeccionan también las marcas de los contenedores de video. HEIC sigue fuera.

El registro de src/photo.rs delega en el trait Decoder mediante accepts y decode. Common adapta BMP, GIF, TIFF y WebP a image. Jpeg y Png emplean zune directamente. Cada módulo opcional tiene su propio adaptador. Los resultados incluyen tamaño original, formato y campos EXIF de cámara y fecha cuando se encuentran. El HUD muestra los datos adicionales al posar el cursor sobre el nombre. La caché contabiliza los píxeles de todos los cuadros.

Para RAW se intentan la vista previa, la imagen incrustada y la miniatura que exponga rawler. El visor envía la primera disponible, reserva una pasada de interfaz para presentarla y desarrolla el sensor en segundo plano. Si falla el revelado conserva la vista previa. Sin vista previa intenta revelar directamente. Un acierto de caché puede entregar el resultado completo de inmediato. El revelado es una interpretación de rawler y no incluye los perfiles de color propietarios de las cámaras.

El límite de 64 MP se aplica a las dimensiones admitidas. Hay controles adicionales sobre cabeceras, planos AV1, datos de entrada y animaciones. No constituyen un límite absoluto de memoria del proceso. Los códecs pueden hacer asignaciones internas antes de devolver dimensiones, especialmente en RAW. Los errores Rust recuperables y el desenrollado de panic se manejan en el hilo de carga. No se pueden recuperar todos los abortos de proceso o fallos de memoria.

## Dependencias verificadas

Consulta de crates.io y los repositorios el 30 de diciembre de 2026. La fecha de registro es updated_at de la ficha. Ninguno de los repositorios consultados figuraba archivado. La actividad de GitHub consta en medidas/repos.txt. Las API se comprobaron en el código descargado y con compilaciones de Rust estable x64 MSVC. Un repositorio activo no garantiza continuidad de mantenimiento.

| Crate | Versión | Ficha actualizada | Licencia declarada | API o papel |
|---|---|---|---|---|
| image | 0.25.10 | 2026-03-10 | MIT o Apache-2.0 | ImageReader, AnimationDecoder, DynamicImage |
| zune-core | 0.5.6 | 2026-12-23 | MIT, Apache-2.0 o Zlib | ZCursor y DecoderOptions |
| zune-jpeg | 0.5.19 | 2026-12-23 | MIT, Apache-2.0 o Zlib | JpegDecoder y decode_headers |
| png | 0.18.1 | 2026-02-14 | MIT o Apache-2.0 | Decoder y next_frame para comparación |
| zune-png | 0.5.4 | 2026-12-23 | MIT, Apache-2.0 o Zlib | PngDecoder y decode_raw |
| kamadak-exif | 0.6.2 | 2026-11-05 | BSD-2-Clause | Reader, Orientation, Model y DateTimeOriginal |
| jxl-oxide | 0.12.6 | 2026-05-29 | MIT o Apache-2.0 | integration::JxlDecoder |
| rav1d | 1.1.0 | 2025-05-07 | BSD-2-Clause | API dav1d_* implementada en Rust |
| avif-parse | 2.1.0 | 2026-03-27 | MPL-2.0 | AvifData, ítems de color y alfa |
| rawler | 0.8.0 | 2026-08-30 | LGPL-2.1 | RawSource, get_decoder, RawDevelop |

rav1d es la publicación estable más antigua del conjunto. Su repositorio recibió actividad reciente. No se usa el decodificador C dav1d. Se desactivaron las características por defecto de rav1d y se habilitaron bitdepth_8 y bitdepth_16. Los auxiliares de compilación cc y nasm-rs aparecen en el árbol de Cargo, aunque la rama de ensamblador está desactivada. No se activa lcms2. Las optimizaciones SIMD de Rust usan intrínsecos. No se sustituyeron libmpv ni el audio. Los archivos de prueba se crearon con herramientas externas, entre ellas FFmpeg, Pillow, pillow-jxl-plugin y tifffile. No se requieren para ejecutar el visor.

## Medición en memoria

Windows 11 Pro x64, compilación release. Se excluyen lectura de disco, creación de ventana y presentación. En PNG se generaron tres imágenes de forma determinista, se preparó un único buffer comprimido por imagen y se comprobó la igualdad de píxeles. Se alternó el orden de los dos decodificadores durante diez rondas después del calentamiento.

| PNG | png | zune-png |
|---|---:|---:|
| RGB 800 × 600 | 2,233 ms | 1,320 ms |
| RGBA 1920 × 1080 | 9,215 ms | 5,520 ms |
| RGB 4000 × 3000 | 113,925 ms | 80,227 ms |

Se eligió zune-png. La prueba mide descompresión y salida de bytes. Otras dependencias todavía pueden traer png de forma transitiva.

Con las tres características activadas se repitió cada prueba de foto de forma aislada cinco veces. Se midió desde la detección en memoria hasta obtener píxeles para egui. Se informa la mediana. Cada fila usa una muestra sintética diferente. Las cifras no sirven para comparar formatos entre sí.

| Muestra | Dimensiones de salida | Mediana |
|---|---|---:|
| JPEG XL | 1920 × 1080 | 112,034 ms |
| AVIF | 1920 × 1080 | 150,953 ms |
| DNG con vista previa, solo primera imagen | 80 × 60 | 0,559 ms |
| DNG sin vista previa, revelado completo | 640 × 480 | 11,699 ms |

El primer uso de RAW incluyó inicialización y llegó a unos 51–57 ms en estas muestras. JPEG XL comenzó en 316 ms durante la integración individual. La configuración final incorpora también rayon a través de rawler y se volvió a medir. Las cifras de esta tabla proceden de medidas/fixture.jxl.txt, medidas/fixture.avif.txt, medidas/preview.dng.txt y medidas/full.dng.txt.

    cargo run --release --locked --manifest-path medidas/png/Cargo.toml
    $env:VISOR_MUESTRA = "tests/muestras/fixture.avif"
    cargo test --release photo::tests::medir -- --ignored --nocapture
    cargo test --release -- --include-ignored

El benchmark se omite por defecto porque necesita una ruta de muestra. En tests/muestras se incluyen AVIF con y sin alfa, JXL y DNG con y sin vista previa. Se usaron imágenes fijas en AVIF y JXL. No se verificaron animaciones de esos dos formatos, secuencias, rejillas AVIF, gestión completa de color HDR/ICC, ni todas las combinaciones de cámaras RAW. Las pruebas de cámaras fueron sintéticas, no una validación de cada modelo.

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
