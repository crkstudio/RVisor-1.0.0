# Memoria y respuesta del visor

Comparación local en Windows x64, release, monitor de 1920 × 1080 a 100 %, ventana de 960 × 600. Se usaron compilaciones con identificador de instancia aislado, un proceso nuevo por versión y el mismo conjunto de nueve JPEG sintéticos de 4000 × 3000. Las vistas resultantes miden 1440 × 1080. No se vació la caché del sistema ni se midió la VRAM.

| Medida | 1.3.0 | 1.4.0 |
| --- | ---: | ---: |
| RAM después de la carga inicial | 220,8 MiB | 79,2 MiB |
| RAM al navegar, mediana | 409,2 MiB | 91,5 MiB |
| RAM en zoom, mediana | 409,2 MiB | 91,4 MiB |
| Pico de RAM del proceso | 446,7 MiB | 172,2 MiB |
| Primer JPEG visible, una apertura | 230 ms | 298 ms |
| Cambio precargado, mediana | 12 ms | 4 ms |
| Primera respuesta al pulsar 1, mediana | 4 ms | 4 ms |
| Detalle a tamaño real desde la pulsación, mediana | 4 ms | 46 ms |
| Cambio en ráfaga, mínimo a máximo | 8–12 ms | 4–93 ms |

Se partió de la foto 3 y se visitaron 4, 5, 6, 7, 6, 5, 4 y 3. Se esperaron 650 ms antes de medir la RAM y pedir el zoom, y 250 ms después de detectar el detalle. El segundo recorrido alternó navegación y zoom sin esas pausas. La versión anterior retenía las fotos ya visitadas. La nueva puede tener que leerlas otra vez al salir de la ventana de cinco. La caída en RAM depende de la carpeta, la resolución, el controlador y la memoria que Windows mantenga residente.

Los tiempos se midieron desde los eventos de teclado hasta detectar el color de la foto, un marcador azul ampliado y una línea blanca de un píxel para el detalle. El sondeo cada 2–3 ms limita la precisión. El tiempo de detalle incluye la respuesta inicial. GetProcessMemoryInfo mide el conjunto residente del proceso, incluidas páginas compartidas. Cada fila de memoria.json guarda el cambio, la respuesta inicial y el detalle en ms, seguidos de dos ternas en MiB, antes y después del zoom. Cada terna contiene WorkingSetSize, PagefileUsage y PeakWorkingSetSize.

Para reproducir, cerrá el visor y ejecutá en la raíz del proyecto con Python, pywin32 y Pillow. Usá los ejecutables de las versiones portátiles descomprimidas, cada uno con sus DLL.

```powershell
python tests/memoria.py C:/VisorAnterior/visor.exe C:/VisorNuevo/visor.exe
```
