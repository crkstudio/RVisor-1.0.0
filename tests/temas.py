import os, tempfile
from hud import *
with tempfile.TemporaryDirectory() as profile:
    os.environ["LOCALAPPDATA"]=profile
    p,h,t=launch()
    try:
        time.sleep(.6)
        click(h,920,38)
        time.sleep(.35)
        shot(h,'preferencias')
        for x in (318,427,533,638):
            click(h,x,226)
            time.sleep(.16)
            shot(h,'tema'+str(x))
            file=Path(profile)/'VisorRust'/'tema.txt'
            print(file.read_text() if file.exists() else "sin tema")
        key(h,27)
        time.sleep(.25)
        print("Esc",gui.IsWindow(h),pixel(h,.1,.1))
    finally:
        close(p,h)
    p,h,t=launch()
    try:
        time.sleep(.65)
        print("Al volver a abrir",pixel(h,.1,.1))
    finally:close(p,h)
