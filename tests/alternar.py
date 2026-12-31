from fotos import *
import sys
exe=sys.argv[1] if len(sys.argv)>1 else 'target/release/visor.exe'
p,h,t=launch(folder/'niño 1.jpg',exe)
try:
    print('Foto inicial',wait(h,t,(25,120,60)))
    for i in range(3):
        for f,c in [(Path('vendor/videos/test.mp4').resolve(),(18,223,175)),(folder/'niño 2.jpg',(50,120,60))]:
            t=time.perf_counter()
            subprocess.run([exe,str(f)],check=True,timeout=4)
            print(f.name,wait(h,t,c,.25,.5,27))
            time.sleep(.25)
finally:
    close(p,h)
