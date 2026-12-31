from fotos import *
import sys
exe=sys.argv[1] if len(sys.argv)>1 else 'target/release/visor.exe'
p,h,t=launch(None,exe)
try:
    for file,color in [(folder/'niño 1.jpg',(25,120,60)),(folder/'niño 2.jpg',(50,120,60)),(folder/'niño 3.png',(75,120,60))]:
        t=time.perf_counter()
        subprocess.run([exe,str(file)],timeout=4,check=True)
        print("IPC",wait(h,t,color),gui.GetWindowText(h))
        time.sleep(.4)
    key(h,70)
    time.sleep(.4)
    print(gui.GetClientRect(h))
    key(h,27)
    time.sleep(.4)
    print(gui.GetClientRect(h))
finally:
    close(p,h)
