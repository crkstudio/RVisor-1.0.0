from fotos import *
for file in sorted(Path("vendor/videos").glob("test.*")):
    p,h,t=launch(file.resolve())
    try:
        print(file,wait(h,t,(18,223,175),.25,.5,30))
        time.sleep(.5)
    finally:
        close(p,h)
