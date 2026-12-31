# Visor 1.6.0 · Primera apertura

Se midió desde antes de crear el proceso hasta detectar el color esperado en el centro de la foto. Se pidió zoom con la tecla 1 de inmediato y se siguió comprobando el centro hasta detectar el marcador azul ampliado. En ambas versiones se conservó el color central en todas las muestras posteriores a la aparición de la foto. El sondeo cada 3 ms no mide la presentación física del monitor.

| Prueba | 1.5.0 | 1.6.0 |
|---|---:|---:|
| Primera foto visible, mediana | 299,5 ms | 134 ms |
| Intervalo observado | 259–860 ms | 119–147 ms |
| Primeras aperturas de hasta 230 ms | 0/10 | 10/10 |
| Zoom visible desde el lanzamiento, mediana | 305 ms | 335,5 ms |
| RAM después de precargar las fotos | 83,1 MiB | 83,0 MiB |
| RAM al navegar, mediana | 90,9 MiB | 94,7 MiB |
| Pico residente durante el recorrido | 172,2 MiB | 175,9 MiB |
| Cambio de foto precargada, mediana | 4 ms | 4 ms |
| Detalle del zoom durante el recorrido, mediana | 47,5 ms | 47 ms |

Se usaron compilaciones release x64 con identificador de instancia aislado, pantalla 1920 × 1080, escala de 100 %, ventana 960 × 600 y un JPEG sintético de 4000 × 3000. Se alternó el orden de las versiones. Cada ensayo estrenó una carpeta de perfil, un proceso y copias independientes del ejecutable y de la foto escritas con FILE_FLAG_NO_BUFFERING y FILE_FLAG_WRITE_THROUGH. No se descartó ninguna primera apertura, incluido el valor atípico de 860 ms.

Esta aproximación al arranque en frío evita reutilizar los mismos archivos. Las DLL del sistema, el controlador, el almacenamiento y otros datos pueden seguir en caché. No se reinició Windows ni se purgó la memoria global. Los tiempos dependen del equipo, la foto y la carga del sistema.

El ensayo de RAM se hizo por separado con nueve JPEG, ocho cambios y ocho ampliaciones, según medidas/memoria.md. Se midió WorkingSetSize, que incluye páginas compartidas, y no se midió la VRAM. Los datos están en medidas/frio.json.

## Reproducción

Con Visor cerrado y Python, pywin32 y Pillow instalados, usá los ejecutables portátiles descomprimidos. Ejecutá desde la raíz del proyecto con la carpeta vendor creada.

```powershell
python tests/frio.py C:/Visor150/visor.exe C:/Visor160/visor.exe
python tests/memoria.py C:/Visor150/visor.exe C:/Visor160/visor.exe
```
