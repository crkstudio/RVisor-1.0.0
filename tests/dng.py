"""Genera dos DNG sintéticos con CFA RGGB y matriz de prueba, sin fotos externas."""
import numpy as np
import tifffile as tif
from pathlib import Path
out=Path('tests/muestras')
tags=[(50706,'B',4,(1,4,0,0),False),(50707,'B',4,(1,1,0,0),False),
      (271,'s',0,'Visor',False),(272,'s',0,'Prueba',False),
      (50708,'s',0,'Visor Prueba',False),(50778,'H',1,21,False),
      (50721,'2i',9,(1,1,0,1,0,1,0,1,1,1,0,1,0,1,0,1,1,1),False),
      (50728,'2I',3,(1,1,1,1,1,1),False)]
cfa=[(33421,'H',2,(2,2),False),(33422,'B',4,(0,1,1,2),False),(50717,'I',1,65535,False)]
raw=np.full((480,640),20000,dtype=np.uint16)
raw[1::2,1::2]=15000
raw[::2,::2]=22000
with tif.TiffWriter(out/'full.dng') as f:
    f.write(raw,photometric=32803,metadata=None,extratags=tags+cfa)
with tif.TiffWriter(out/'preview.dng') as f:
    f.write(np.full((60,80,3),(45,108,224),np.uint8),photometric='rgb',metadata=None,subfiletype=1,subifds=1,extratags=tags)
    f.write(raw,photometric=32803,metadata=None,extratags=cfa)
# DNG clásico almacena SubIFDs como LONG (4). tifffile usa IFD (13).
with tif.TiffFile(out/'preview.dng') as f:
    entry=f.pages[0].tags[330].offset
with (out/'preview.dng').open('r+b') as f:
    f.seek(entry+2)
    f.write((4).to_bytes(2,'little'))
