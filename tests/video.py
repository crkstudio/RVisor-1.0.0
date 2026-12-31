from fotos import *
p,h,t=launch(Path("vendor/videos/test.mp4").resolve())
try:
    print("Video",wait(h,t,(18,223,175),.25,.5,27))
    time.sleep(.5)
    key(h,32)
    time.sleep(.3)
    a=[pixel(h,.5,.94),pixel(h,.5,.15)]
    time.sleep(2.3)
    print(a,[pixel(h,.5,.94),pixel(h,.5,.15)])
    key(h,32)
    key(h,38)
    time.sleep(.35)
    key(h,40)
    time.sleep(.3)
finally:
    close(p,h)

