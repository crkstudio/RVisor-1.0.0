import subprocess, time, ctypes
from pathlib import Path
import win32gui as gui, win32process
from PIL import Image
ctypes.windll.user32.SetProcessDpiAwarenessContext(-4)
dc=gui.GetDC(0)
folder=Path("vendor/fotos").resolve()
folder.mkdir(parents=True,exist_ok=True)
def generate():
    for i,ext in enumerate(["jpg","jpg","png","bmp","tiff","gif","webp","jpg"],1):
        im=Image.new("RGB",(4000,3000) if i<=2 else (360,240),(25*i,120,60))
        file=folder/f"niño {i if i<8 else 10}.{ext}"
        if i in (6,7):
            im.save(file,save_all=True,append_images=[Image.new("RGB",im.size,(10,60,180))],duration=200,loop=0)
        else:
            im.save(file)
    (folder/"niño 9.jpg").write_bytes(b"invalid")

def launch(file=None,exe='target/release/visor.exe'):
    t=time.perf_counter()
    p=subprocess.Popen([exe,'--benchmark']+([str(file)] if file else []),stdout=subprocess.PIPE)
    window=[]
    def find(h,_):
        if gui.IsWindowVisible(h) and win32process.GetWindowThreadProcessId(h)[1]==p.pid and 'Visor' in gui.GetWindowText(h):
            window.append(h)
    while not window and time.perf_counter()-t<6:
        gui.EnumWindows(find,None)
        time.sleep(.003)
    assert window,p.poll()
    return p,window[0],t

def pixel(h,x=.5,y=.5):
    _,_,w,b=gui.GetClientRect(h)
    client=gui.GetDC(h)
    try:
        v=gui.GetPixel(client,int(w*x),int(b*y))
    finally:
        gui.ReleaseDC(h,client)
    return tuple((v>>i)&255 for i in (0,8,16))
def wait(h,t,color,x=.5,y=.5,tol=10):
    while time.perf_counter()-t<4:
        if all(abs(a-b)<tol for a,b in zip(pixel(h,x,y),color)):
            return round((time.perf_counter()-t)*1000)
        time.sleep(.003)
    raise AssertionError((gui.GetWindowText(h),pixel(h,x,y),color))
def key(h,k):
    code=ctypes.windll.user32.MapVirtualKeyW(k,0)<<16|1
    gui.PostMessage(h,256,k,code)
    gui.PostMessage(h,257,k,code|0xc0000000)
def close(p,h):
    if gui.IsWindow(h):gui.PostMessage(h,16,0,0)
    print(p.communicate(timeout=5)[0].decode(errors="replace"),p.returncode)
if __name__=="__main__":
    generate()
    p,h,t=launch(folder/"niño 1.jpg")
    try:
        for i in range(1,9):
            if i>1:
                time.sleep(.35)
                t=time.perf_counter()
                key(h,39)
                if i==8:
                    time.sleep(.35)
                    print(gui.GetWindowText(h))
                    key(h,39)
            print(i,wait(h,t,(25*i,120,60)),gui.GetWindowText(h))
            if i in (6,7):
                print("animado",wait(h,t,(10,60,180)))
    finally:
        close(p,h)


