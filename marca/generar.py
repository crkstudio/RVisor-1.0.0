"""Regenerar con Python, resvg-py y Pillow."""
from pathlib import Path
from io import BytesIO
from struct import pack
from PIL import Image
from resvg_py import svg_to_bytes

root = Path(__file__).resolve().parent
svg = (root / 'visor.svg').read_text()
def render(source):
    return Image.open(BytesIO(svg_to_bytes(svg_string=source))).convert('RGBA')

logo = render(svg)
logo.save(root / 'visor.png')
flat = render(svg.replace('opacity=".8"', 'opacity="0"').replace(
    '<use href="#r"/>', '<use href="#r" transform="translate(-64 -64) scale(1.25)"/>'))
sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
header = pack('<HHH', 0, 1, len(sizes))
data = bytearray()
for n in sizes:
    icon = (flat if n <= 48 else logo).resize((n,n), Image.Resampling.LANCZOS)
    if n == 64:
        (root / 'visor.rgba').write_bytes(icon.tobytes())
    buf = BytesIO()
    icon.save(buf, format='PNG')
    png = buf.getvalue()
    header += pack('<BBBBHHII', n%256, n%256, 0, 0, 1, 32, len(png),
                   6 + 16*len(sizes) + len(data))
    data.extend(png)
(root / 'visor.ico').write_bytes(header + data)
mark = render(svg.replace('<rect width="512" height="512" rx="90" fill="#000"/>', ''))
mark = mark.crop((192,192,832,832)).resize((192,192), Image.Resampling.LANCZOS)
(root / 'simbolo.alpha').write_bytes(mark.getchannel('A').tobytes())
logo.resize((320,320), Image.Resampling.LANCZOS).save(root / 'preview.png')
