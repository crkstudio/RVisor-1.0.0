from fotos import launch, close, key, pixel, wait, Path, time, gui, Image, win32process
from statistics import median
import sys, tempfile, os, json

def memory(p):
    counters = win32process.GetProcessMemoryInfo(p._handle)
    return [round(counters[k]/1048576,1) for k in ('WorkingSetSize','PagefileUsage','PeakWorkingSetSize')]

def color(i):
    return (22*i,80,42)

def measure(exe,folder):
    p,h,t=launch(folder/'3.jpg',exe)
    try:
        assert gui.GetClientRect(h)==(0,0,960,600)
        result={'inicio':wait(h,t,color(3))}
        time.sleep(1.5)
        result['inicial']=memory(p)
        rows=[]
        current=3
        for i in (4,5,6,7,6,5,4,3):
            t=time.perf_counter()
            key(h,39 if i>current else 37)
            elapsed=wait(h,t,color(i))
            current=i
            time.sleep(.65)
            normal=memory(p)
            t=time.perf_counter()
            key(h,49)
            first=wait(h,t,(20,40,220),.6875,.5,25)
            while pixel(h,.75,.5)[0]<215:
                assert time.perf_counter()-t<4, pixel(h,.75,.5)
                time.sleep(.002)
            full=round((time.perf_counter()-t)*1000)
            time.sleep(.25)
            rows.append([elapsed,first,full,*normal,*memory(p)])
        result['filas']=rows
        result['medianas']=list(map(median,zip(*rows)))
        rapid=[]
        # Alternar zoom y navegación antes de completar la lectura del original.
        for i in (4,5,6,7,6,5,4,3):
            t=time.perf_counter()
            key(h,39 if i>current else 37)
            rapid.append(wait(h,t,color(i)))
            current=i
            key(h,49)
            wait(h,t,(20,40,220),.6875,.5,25)
        key(h,48)
        time.sleep(.8)
        assert all(abs(a-b)<10 for a,b in zip(pixel(h,.6875,.5),color(3)))
        result['rapidos']=rapid
        result['tras_ajustar']=memory(p)
        print(json.dumps(result),flush=True)
    finally:
        close(p,h)

def fixture(tmp):
    d=Path(tmp)/'fotos'
    d.mkdir()
    for i in range(1,10):
        im=Image.new('RGB',(4000,3000),color(i))
        im.paste((20,40,220),(2140,1350,2220,1650))
        im.paste((0,0,0),(2230,1350,2250,1650))
        im.paste((255,255,255),(2240,1350,2241,1650))
        im.save(d/f'{i}.jpg',quality=97,subsampling=0)
    return d

if __name__=='__main__':
    with tempfile.TemporaryDirectory() as tmp:
        os.environ['LOCALAPPDATA']=tmp
        d=fixture(tmp)
        for exe in sys.argv[1:]:
            measure(exe,d)
