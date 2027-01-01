<div align="center">

<img src="https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/marca/visor.svg" width="84" height="84" alt="RVisor logo">

# RVisor

**English** · [Español](README.es.md)

**Photo and video viewer for Windows x64**

Open a photo, browse the folder with the arrow keys, and play videos in the same window.<br>
Convert images while keeping the originals intact.

**[Download installer](https://github.com/crkstudio/RVisor-1.0.0/releases/download/v1.14.1/Visor-1.14.1-x64.exe)** · **[Download portable ZIP](https://github.com/crkstudio/RVisor-1.0.0/releases/download/v1.14.1/Visor-1.14.1-portatil-x64.zip)**

[Version 1.14.1](https://github.com/crkstudio/RVisor-1.0.0/releases/tag/v1.14.1) · [Latest release](https://github.com/crkstudio/RVisor-1.0.0/releases/latest) · [SHA-256 checksums](https://github.com/crkstudio/RVisor-1.0.0/releases/download/v1.14.1/SHA256-1.14.1.txt) · [GPL-3.0-or-later](LICENSE)

</div>

![RVisor showing a mountain landscape with Liquid Glass zoom controls](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/visor.webp)

## Getting started

- **Photos** · Drop a file into the window or press **Ctrl + O**. Zoom with the mouse wheel and press **I** to see image details.
- **Video** · Pause with **Space**, skip forward five seconds with **Ctrl + →** and save a frame with **S**.
- **Conversion** · Press **Ctrl + E** to save a PNG, JPG, WebP, BMP, or TIFF copy at 100%, 50%, or 25% of the original size.

| Home and recent files | Image conversion |
|:---:|:---:|
| [![RVisor home screen with shortcuts to open, download, and convert files](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/inicio.webp)](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/inicio.webp) | [![Format and size options for saving a copy](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/convertir.webp)](https://raw.githubusercontent.com/crkstudio/RVisor-1.0.0/main/docs/capturas/convertir.webp) |

[Installation](#installation-and-usage) · [Formats](#supported-formats) · [Shortcuts](#controls) · [Build](#building-from-source) · [Report an issue](https://github.com/crkstudio/RVisor-1.0.0/issues/new)

## Installation and usage

Run `Visor-1.14.1-x64.exe` to install RVisor for your account in `%LOCALAPPDATA%\Programs\VisorRust` and add a Start menu shortcut. To associate file types with Visor, open **Settings → Apps → Default apps** in Windows. The installer leaves `UserChoice` values unchanged. You can uninstall Visor from **Installed apps**.

For the portable edition, extract the entire ZIP into a folder and run `visor.exe`. Keep all three DLLs next to the executable. Open a photo or video with **Ctrl + O**, drag it into the window, or run `visor.exe "C:\Photos\vacation 1.jpg"`. Opening another file reuses the same window in your session. Both editions share the volume setting and log. Uninstalling preserves your preferences.

RVisor targets Windows 10 version 1809 or later and Windows 11. It requires 64-bit Windows and a graphics driver that supports desktop OpenGL. Testing used Windows 11 Pro build 22631, a GTX 1650, and a Kingston SA400S37240G SSD. Windows may warn you because the project binaries are unsigned. Compare the download's SHA-256 hash with the checksums provided with the release.

## Supported formats

- **Photos** · JPG, JPEG, PNG, BMP, TIF, TIFF, GIF, and WebP, including animated GIF and WebP. JPEG XL, AVIF, and RAW are enabled by default. RVisor doesn't support HEIC. The file details panel shows available EXIF data.
- **Video** · MP4, MOV, MKV, AVI, and WebM. Audio plays automatically when the file contains an audio track that libmpv can decode.

The installer also offers file associations for .jxl, .avif, .dng, .arw, .nef, .nrw, .cr2, .cr3, .crw, .raf, .rw2, .orf, .pef, .srw, .rwl, and .raw. RAW support depends on the file signature, camera model, and rawler. See the [decoder notes](DECODIFICADORES.md) for test results, limitations, and licenses.

## Controls

| Action | Shortcut or gesture |
|---|---|
| Previous or next file in natural filename order | ← or → |
| Open a file | Ctrl + O or drag and drop |
| Pause or resume | Space |
| Skip back or forward 5 seconds | Ctrl + ← or Ctrl + → |
| Raise volume, lower volume, or mute | ↑, ↓, or M |
| Zoom or pan | Scroll over the image or drag it |
| Fit to window or view at actual size | 0 or 1 |
| Rotate the view without changing the file | R |
| Toggle full screen | F or double-click |
| Show or hide the HUD | H |
| Show file details | I |
| Zoom in | Z |
| Capture a video frame | S |
| Loop video | L |
| Move to the Recycle Bin | Delete |
| Exit full screen, return home, or close the viewer | Esc |

Controls disappear after two seconds of inactivity. RVisor sorts filenames with `StrCmpLogicalW` independently of File Explorer's grouping and filters.

Viewing a file leaves it unchanged. RVisor disables external mpv settings, user scripts, ytdl, external references, and automatic loading of external subtitles and audio. It accepts local and UNC paths. RVisor collects no telemetry. Optional update checks and manual downloads require internet access. Network folders require a connection to the server. Third-party library traffic hasn't been audited.

## Settings and conversion

Press **Ctrl + ,** or click the settings button in the top bar. Under **General y HUD**, choose a theme, adjust the controls' hide delay, and choose whether to confirm moves to the Recycle Bin. Under **Imagen y color**, adjust zoom, navigation arrows, resolution, and accent color. Click **Guardar cambios** to save.

The home screen lists recent files. You can also reopen them from the RVisor menu. RVisor stores up to six paths with file details and thumbnails in `%LOCALAPPDATA%\VisorRust\recent.json`. It saves starred paths in `favoritos.json` in the same folder.

Press **Ctrl + K** or **Ctrl + E** to open the converter. Use the current photo or choose another one. Select PNG, JPG, lossless WebP, BMP, or TIFF and choose 100%, 50%, or 25% of the original size. JPG offers three quality levels and places transparent areas over white. Choose an unused filename when saving a copy. The converter never overwrites the original.

Conversion applies the file's EXIF orientation and ignores rotation and zoom in the viewer. Output uses 8 bits per channel and omits metadata and color profiles. The converter doesn't support animation. Large images temporarily require extra RAM.

## Liquid Glass on Windows

Select **Configuración → Imagen y color → Estilo → Glass** and save your changes. RVisor adapts the [RustyFiles HyperGlass shader](https://github.com/gelenmedya/rustyfiles/blob/9f06a995022e3d4cdfbd04bc2d66f9fe2e4b2403/crates/rf-glass/src/glass.hlsl) to GLSL 3.30. The window uses a Windows acrylic backdrop. Menus and cards stay solid. The HUD refracts only the parts of the window displaying an image or video. The shader calculates edge refraction, dispersion, blur, and reflections. RVisor uses opaque surfaces when Windows disables transparency or the GPU doesn't support the effect. See the [MIT license](licencias/RustyFiles.txt).

Launching at Windows startup is optional and off by default. Enabling it registers the executable path for your account. If you use the portable edition, turn it off before moving or deleting the folder. The Windows settings button opens **Default apps**. Install Visor to register it there, then choose your file associations.

## Home screen shortcuts

**Convertir archivo** opens the converter in Settings (**Ctrl + E**). To download a video, select **Descargar archivo**, paste the HTTPS link to a public TikTok, X/Twitter, or Instagram post, select **Descargar MP4**, and choose a folder. You can open the saved video from the panel.

The native Rust downloader reads the post's public page or data and saves the first direct MP4 it finds, up to 2 GiB. It uses a temporary session without accessing your browser accounts. It can't run JavaScript, process HLS playlists, or combine separate audio and video streams. Downloads may fail if the site requires a login, presents a challenge, or provides no direct link. RVisor validates the temporary file before saving and never overwrites existing files. Availability and access restrictions vary by site. Only download content you have permission to save.

If X doesn't respond or the video download fails, RVisor automatically queries `api.fxtwitter.com` with the public post ID, omitting the link's query parameters. The MP4 comes from X's network. If all alternatives fail, the button lets you retry without displaying an error message. RVisor contacts TikTok and Instagram directly.

The three links for additional formats open external services in your browser. RVisor doesn't send them the link you pasted.

## Updates from GitHub

At startup and every four hours, RVisor checks GitHub Releases for the latest stable version. If an update is available, RVisor downloads the package and verifies its size, version, and signature. It waits for active downloads and conversions to finish, closes, installs the update, and reopens. The official portable edition updates in place and needs write access to its folder.

Under **Configuración → Actualizaciones**, you can turn off **Actualizar y reiniciar automáticamente**, check manually, or select a signed `.visor` file. If you previously disabled automatic checks, RVisor keeps that preference.

To publish a stable release, update `Cargo.toml` and `Cargo.lock`, build the package with `cargo xtask empaquetar --firmar`, and verify the signature with `cargo test --release --bin visor paquete_firmado -- --ignored`. Draft a GitHub release tagged `vX.Y.Z`. Attach `Visor-X.Y.Z-x64.visor`, the installer, portable ZIP, source code, and checksums. Once all uploads finish, publish it as the latest release. Forks must change the repository in `src/update/github.rs` and use their own signing key.

## Local updates

To upgrade from version 1.6.0 or earlier, close Visor and run the `.exe` installer. The wizard offers to create a shortcut and preserves your preferences. For later versions, open **Configuración → Actualizaciones** and select a `.visor` file for a newer version. Visor checks the signature and version before enabling **Cerrar Visor e instalar**. The wizard installs the app for your account. To keep using the portable edition, replace it with the contents of the new ZIP.

The `.visor` package carries an ECDSA P-256 signature over the SHA-256 hash of the product and version header and the installer. Package signing is independent of Authenticode. The `.exe` installer has no Windows publisher certificate.

For release maintenance, `examples/publicar.rs` uses the `VisorRust.Distribucion.1` user key from the Windows CNG software provider. Only the public key, `marca/visor.pub`, ships with the project. Regular packaging doesn't require the private key. To publish compatible updates, use the original release machine and user profile and add `--firmar` to the packaging command. Publishing updates for that installation requires the private key. For an independent distribution, start a separate chain of trust by running `cargo run --example publicar -- --init` in a separate source tree without `visor.pub`. Run `cargo xtask logo` to regenerate the wizard artwork.

## Performance and limits

Pass `--benchmark` to the first process to log file opening times to `%LOCALAPPDATA%\VisorRust\visor.log` and redirected output. The log rotates above 1 MiB and retains one backup. RVisor saves the volume setting in `volumen.txt`. Internal photo timing ends at the texture request. Video timing ends when RVisor receives `PlaybackRestart`. To measure when content actually appears, we also use an external process that checks desktop pixels.

RVisor preloads two photos on either side of the current one. It wraps around at folder boundaries and skips videos. Each photo fits the monitor's physical pixels, accounting for orientation and leaving smaller images at their original size. The LRU cache also caps preview textures and animation frames at 512 MiB. This excludes temporary decoder buffers, zoom detail, graphics driver memory, and video.

When you zoom in, RVisor immediately displays the available texture. If the texture was downscaled, RVisor rereads the file to load the original detail up to the GPU limit. Fitting the image to the window or navigating away releases the detail texture. Zoom percentages refer to the original dimensions. Decoding may temporarily produce a full raster even for a screen-sized preview. For still images, RVisor releases both copies from RAM after transfer. Animated GIF and WebP files retain extra frames for looping.

Since version 1.6.0, the first opaque still image can appear before OpenGL initializes. GDI draws it in the same window and shares the buffer with egui to avoid decoding twice. RVisor waits up to 85 ms for the image. If it takes longer or requires transparency or animation, RVisor uses the regular rendering path. Controls become available once OpenGL finishes initializing. With `--benchmark`, RVisor logs the GDI display time separately from the first egui frame.

The `deps/glutin-winit` directory contains MIT-licensed glutin-winit 0.5.0. A local change in `src/lib.rs` allows one draw to the window before WGL initializes. Cargo uses this copy through `[patch.crates-io]`. Keep the directory when building.

RVisor discards stale requests. Image files can be up to 256 MiB, with up to 64 million pixels and 65,536 pixels per axis. RVisor decodes animations in memory, with limits of 4,096 frames and 256 MiB combined. It downscales images that exceed the available texture size. A corrupt file may display an error, but you can still move on. RVisor lists folder contents after loading the file and coordinates the session through a mutex and a local named pipe.

## Building from source

Use stable Rust for x64 MSVC, Visual Studio Build Tools with the Desktop development with C++ workload, the Windows SDK, `curl.exe`, and `tar.exe` with 7z support. The preparation step downloads mpv and Vulkan, verifies checksums, and locates the MSVC tools.

    cargo xtask preparar
    cargo xtask logo
    cargo build --release --locked
    cargo xtask empaquetar

Build output goes to `dist`. The installer and uninstaller are per-user Windows programs written in Rust. The package includes the portable edition, source code, and licenses. The installer registers supported formats and leaves your default app choices intact. Close the viewer before updating. Signing the `.visor` package requires the original distribution key.

To build without optional decoders, run `cargo build --release --no-default-features`. The standard distribution enables `raw`, `avif`, and `jxl`.

## Tests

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

Window tests use a temporary profile and require a visible desktop. Screenshots go to `target`. Generating test clips requires FFmpeg on your `PATH`. Run `cargo xtask dng` to regenerate synthetic DNG files. To compare executables, run `cargo xtask prueba` followed by `apertura`, `memoria`, or `frio` and the executable paths.

## License

Copyright © 2026 crkstudio. The original Visor code is available under the [GNU General Public License](LICENSE), version 3 or later, without warranty. Third-party components retain their own licenses. See the [licenses directory](licencias) and each component's notices.

## Components and licenses

- `libmpv-2.dll` comes from the [20261210 mpv build](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210), package `mpv-dev-x86_64-20261210-git-afd386480c.7z`. The verified package SHA-256 matches the published value of `9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5`. The DLL SHA-256 is `0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a`.
- The build uses [mpv v0.42.0-269-gafd386480](https://github.com/mpv-player/mpv/tree/afd386480c) and [FFmpeg N-129782-ga08586ab6](https://github.com/FFmpeg/FFmpeg/tree/a08586ab6). The configuration omits `-Dgpl=false`, so we treat this binary as GPLv2+. See `licencias/mpv-Copyright.txt` and the included GPL and LGPL texts. Third-party sources are available separately. See the [mpv source](https://github.com/mpv-player/mpv/archive/afd386480c.tar.gz), [FFmpeg source](https://github.com/FFmpeg/FFmpeg/archive/a08586ab6.tar.gz), [build recipes and dependencies](https://github.com/shinchiro/mpv-winbuild-cmake/tree/20261210), and [build log](https://github.com/shinchiro/mpv-winbuild-cmake/actions/runs/48435676886). `Cargo.lock` pins the remaining Rust dependencies. Download them with `cargo vendor --locked`.
- The libmpv2 and libmpv2-sys bindings declare LGPL-2.1. The file `licencias/Rust.txt` lists crate versions, links, licenses, and notices.
- The mpv DLL requires the `vulkan-1.dll` loader even when rendering with OpenGL. The distribution includes the LunarG VulkanRT x64 1.4.370.0 loader and its license, along with `vcruntime140.dll` from the official MSVC redistributable under the Microsoft Visual Studio terms.
