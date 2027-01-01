# RVisor 1.16.0 en Windows x64

El mayor ahorro se observó al abrir un JPEG de 48 megapíxeles. La memoria residente máxima del proceso bajó un 53,5 % frente a la compilación local 1.15.5. El menú mantuvo un consumo similar. La comparación no demuestra una mejora general de 10×.

| Mediana | 1.15.1 publicada | 1.15.5 local | 1.16.0 final |
|---|---:|---:|---:|
| Menú sin archivo, ventana visible | 442,55 ms | 429,37 ms | 440,11 ms |
| Menú, RAM residente | 109,65 MiB | 109,64 MiB | 109,92 MiB |
| Menú, memoria privada comprometida | 167,04 MiB | 168,05 MiB | 168,07 MiB |
| JPEG al iniciar, solicitud de textura | 421 ms | 421 ms | 427 ms |
| JPEG al iniciar, pico de RAM residente | 257,57 MiB | 256,05 MiB | 118,99 MiB |
| JPEG al iniciar, pico de memoria privada | 322,77 MiB | 321,89 MiB | 193,14 MiB |
| JPEG con la app abierta, solicitud de textura | 319 ms | 303,5 ms | 256 ms |
| PNG al iniciar, solicitud de textura | 445 ms | 412 ms | 425 ms |

## Método

Se usó un Core i5-9400F, una GeForce GTX 1650 y una pantalla de 1360 × 768. Se ejecutaron las ediciones portátiles anteriores y la compilación final optimizada, cada una con un perfil temporal vacío, una sesión independiente y la opción `--benchmark`. Esta opción desactiva las actualizaciones automáticas.

- Se hicieron tres arranques por versión y escenario. Se alternaron las versiones en la serie inicial y se repitió la serie de la 1.16.0 después del ajuste de SVG. El sistema operativo pudo reutilizar su caché de archivos. Las diferencias pequeñas de tiempo pueden deberse a la variabilidad entre ejecuciones.
- El tiempo del menú va desde la creación del proceso hasta detectar su ventana visible con título. Los tiempos de imagen son registros internos hasta solicitar el dibujo de la textura. Ninguna de esas marcas mide la presentación física del fotograma.
- La RAM es el conjunto de trabajo del proceso en Windows. Se tomaron muestras cada 50 ms desde 1,5 s después del lanzamiento durante 4 s en el menú y 0,65 s en imágenes. Se informa la mediana de los promedios de cada ejecución y, por separado, los picos que registra Windows. En el menú el contador de tiempo de CPU no avanzó durante esas ventanas en las tres versiones. No se midieron la VRAM ni la energía.
- Se usaron un JPEG sintético de 8000 × 6000 a calidad 89 y un PNG RGBA de 1280 × 720. Para el JPEG con la app abierta se envió el mismo archivo por el canal local del visor desde rutas distintas, cada una en su propia carpeta, para evitar aciertos de la caché de texturas. Se descartó la primera apertura de calentamiento y se midieron las seis siguientes con el tema translúcido de esa versión.

## Primera apertura de SVG

Una muestra adicional con la aplicación abierta y un SVG de 900 × 600 con desenfoque gaussiano registró 45 ms en la 1.15.1 y 4340 ms en la 1.15.5. En la 1.16.0 la primera vista rasterizada se solicitó a los 48 ms y el dibujo vectorial a los 5324 ms desde la apertura. La vista previa tiene un límite de 1280 × 960. Al ampliar antes de que esté listo el motor vectorial se puede ver menos detalle. Esta observación es de una sola ejecución por versión.

[Mediciones individuales en CSV](benchmark-1.16.0.csv)
