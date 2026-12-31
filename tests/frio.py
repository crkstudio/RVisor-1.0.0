"""Una primera ejecución por copia, sin purgar la caché del sistema."""
import ctypes as c
import json
import os
import sys
import tempfile
from pathlib import Path
from statistics import median
import win32file as wf
import time
from fotos import launch, gui, key, pixel, wait
from memoria import fixture

def independent(path, data):
    # Escribir cada copia fuera de la caché de archivos de Windows.
    size = (len(data) + 4095) & ~4095
    storage = c.create_string_buffer(size + 4096)
    start = (c.addressof(storage) + 4095) & ~4095
    c.memmove(start, data, len(data))
    handle = wf.CreateFile(str(path), wf.GENERIC_WRITE, 0, None, wf.CREATE_NEW,
                           wf.FILE_FLAG_NO_BUFFERING | wf.FILE_FLAG_WRITE_THROUGH, None)
    try:
        buf = (c.c_ubyte * size).from_address(start)
        status, count = wf.WriteFile(handle, memoryview(buf))
        assert status == 0 and count == size

    finally:
        handle.Close()
    if size!=len(data):
        os.truncate(path,len(data))

def once(exe,path):
    p,h,t=launch(path,exe)
    try:
        visible=wait(h,t,(66,80,42))
        key(h,49)
        changes=0
        while time.perf_counter()-t < 4:
            if not all(abs(a-b)<10 for a,b in zip(pixel(h),(66,80,42))):
                changes+=1
            if all(abs(a-b)<25 for a,b in zip(pixel(h,.6875,.5),(20,40,220))):
                return visible,round((time.perf_counter()-t)*1000),changes
            time.sleep(.003)
        raise AssertionError(("zoom",visible,changes,pixel(h,.6875,.5)))
    finally:
        gui.PostMessage(h,16,0,0)
        p.communicate(timeout=6)
        assert p.returncode==0
        time.sleep(.12)

if __name__ == "__main__":
    files = {p: Path(p).read_bytes() for p in sys.argv[1:]}
    runs = {p: [] for p in files}
    with tempfile.TemporaryDirectory(dir="vendor") as tmp:
        root = Path(tmp).resolve()
        jpg = (fixture(root)/"3.jpg").read_bytes()
        for i in range(10):
            for exe in list(files)[::1 if i%2 == 0 else -1]:
                case = root / f"run{len(list(root.iterdir()))}"
                case.mkdir()
                os.environ["LOCALAPPDATA"] = str(case)
                independent(case/"visor.exe",files[exe])
                independent(case/"foto.jpg",jpg)
                runs[exe].append(once(case/"visor.exe",case/"foto.jpg"))
        for exe, rows in runs.items():
            values, zoom, changes = zip(*rows)
            print(json.dumps(dict(exe=exe, ms=values, mediana=median(values),
                                  objetivo=sum(ms<=230 for ms in values),
                                  zoom=zoom, mediana_zoom=median(zoom), cambios=changes)))
