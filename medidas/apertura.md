# Apertura de Visor 1.5.0

La nueva versión empieza a leer y preparar la primera foto mientras Windows crea la ventana y eframe inicializa OpenGL. El trabajo arranca después de validar el archivo y comprobar la instancia única. El hilo de interfaz nunca espera al decodificador. Se mantiene la ventana de cinco fotos a resolución de pantalla y el detalle a demanda. Al cambiar de monitor se comprueban los límites de tamaño de nuevo.

## Comparación en Windows x64

Se usaron compilaciones release con un identificador de instancia aislado. Cada apertura lanzó un proceso nuevo con el mismo JPEG sintético de 4000 × 3000, en una carpeta con nueve imágenes. Pantalla de 1920 × 1080, ventana de 960 × 600. Se midió desde antes de crear el proceso hasta detectar el color esperado en el centro del área de la foto, con sondeo cada 3 ms. Se alternó el orden de las versiones. El tiempo interno de --benchmark excluye parte de ese intervalo.

| Medida | 1.4.0 | 1.5.0 |
|---|---:|---:|
| Primera ejecución, fuera de la mediana | 212 ms | 266 ms |
| Mediana de 12 aperturas posteriores | 216,5 ms | 185 ms |
| Mínimo y máximo de las 12 | 205–268 ms | 172–200 ms |
| Aperturas de hasta 230 ms contando la primera | 10 de 13 | 12 de 13 |
| Mediana de RAM al navegar | 85,0 MiB | 84,9 MiB |
| Pico de RAM del recorrido | 167,1 MiB | 166,9 MiB |
| Foto precargada | 4 ms | 4 ms |
| Primera respuesta de zoom | 4 ms | 4 ms |
| Detalle original al ampliar | 46,5 ms | 47 ms |

En una compilación intermedia, la primera apertura tardó 300 ms y la mediana de las 12 siguientes fue 183,5 ms. No se vació la caché de Windows. Los resultados no garantizan la apertura en frío ni son extrapolables a todos los formatos. Una comprobación adicional de video 1080p dio 1423 ms durante la compilación de producción y entre 339 y 393 ms en las tres repeticiones posteriores de 1.5.0.

Las cifras de memoria y zoom corresponden a un recorrido separado de ocho cambios y ocho ampliaciones, según medidas/memoria.md. El consumo representa la RAM residente del proceso, sin medir VRAM. Los tiempos de inicio y los recorridos finales se guardan en medidas/apertura.json.

## Repetir la prueba

Cerrá el visor antes de ejecutar las pruebas con Python, pywin32 y Pillow. Usá los dos ejecutables portátiles descomprimidos con sus DLL. Ejecutá desde la raíz del proyecto con la ventana visible y escala al 100 %.

```powershell
python tests/apertura.py C:/Visor140/visor.exe C:/Visor150/visor.exe
python tests/memoria.py C:/Visor140/visor.exe C:/Visor150/visor.exe
```
