from fotos import *
from hud import shot,click
import sys
exe=sys.argv[1] if len(sys.argv)>1 else "target/release/visor.exe"
root=Path("tests/muestras").resolve()
for case in ["fixture.avif","fixture.jxl","preview.dng","full.dng"]:
    p,h,t=launch(root/case,exe)
    try:
        if case.startswith("fixture"):
            print(case,wait(h,t,(48,160,128),.5,.5,12))
        else:
            while time.perf_counter()-t<6 and max(pixel(h,.4,.4))<60:
                time.sleep(.005)
            print(case,round((time.perf_counter()-t)*1000),pixel(h,.4,.4))
            assert max(pixel(h,.4,.4))>=60
        time.sleep(.25)
        shot(h,case)
    finally:
        close(p,h)
