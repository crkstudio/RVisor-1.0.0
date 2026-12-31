# Identidad de Visor

La R blanca integra el triángulo de reproducción en el espacio interior. Usá el símbolo solo en la pantalla de inicio y el cuadrado negro con esquinas transparentes en Windows. Dejá libre alrededor del símbolo al menos un cuarto de su altura.

| Uso | Color |
| --- | --- |
| Icono | #000000 |
| Fondo del visor | #070708 |
| Paneles | #121214 al 90 % |
| Texto principal y acción | #FFFFFF |
| Atajos | #A4A4A4 |

La interfaz usa la familia proporcional de egui. La instrucción principal mide 18 puntos, la acción 16 y el atajo 13. Los acentos de reproducción son personalizables.

Editá visor.svg y ejecutá python marca/generar.py desde la raíz con Pillow y resvg-py instalados. Para tamaños de hasta 48 píxeles se amplía el símbolo y se elimina el halo. La compilación de Rust usa directamente los archivos generados.
