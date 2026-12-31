"""Ejecutar desde la raíz con dos rutas a visor.exe y sin instancias abiertas."""
import json
import os
import sys
import tempfile
import time
from pathlib import Path
from statistics import median
from fotos import launch, wait, gui
from memoria import color, fixture

def once(exe, path):
    p, h, t = launch(path, exe)
    try:
        ms = wait(h, t, color(3))
    finally:
        gui.PostMessage(h, 16, 0, 0)
        p.communicate(timeout=6)
        assert p.returncode == 0
    time.sleep(.12)
    return ms

if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        os.environ["LOCALAPPDATA"] = tmp
        folder = fixture(tmp)
        runs = {exe: [] for exe in sys.argv[1:]}
        for i in range(13):
            for exe in list(runs)[::1 if i%2==0 else -1]:
                runs[exe].append(once(exe,folder/"3.jpg"))
        for exe, times in runs.items():
            data = times[1:]
            print(json.dumps(dict(exe=exe, warmup=times[0], ms=data,
                                  mediana=median(data), bajo_objetivo=sum(t<=230 for t in data))))
