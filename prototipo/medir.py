"""Medición externa. Mantener la ventana de prueba visible y sin obstrucciones."""
import ctypes
import subprocess
import sys
import time
from pathlib import Path
import win32gui as gui
import win32process

ctypes.windll.user32.SetProcessDpiAwarenessContext(-4)
clock = time.perf_counter
dc = gui.GetDC(0)

def rgb(hwnd, x, y):
    _, _, w, h = gui.GetClientRect(hwnd)
    pt = gui.ClientToScreen(hwnd, (int(w*x), int(h*y)))
    color = gui.GetPixel(dc, *pt)
    return tuple((color >> i) & 255 for i in (0,8,16))

def green(c):
    return all(abs(a-b)<25 for a,b in zip(c,(18,223,175)))

def find(hwnd, result):
    if gui.IsWindowVisible(hwnd) and win32process.GetWindowThreadProcessId(hwnd)[1]==result[0] and gui.GetWindowText(hwnd).startswith("Visor"):
        result.append(hwnd)

def run(mode):
    cmd = ["target/release/visor.exe","--benchmark","--"+mode,str(Path("vendor/prueba ñ.mp4").resolve())]
    start = clock()
    p = subprocess.Popen(cmd,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
    old=None
    try:
        handles = [p.pid]
        hwnd = None
        while clock()-start<6 and p.poll() is None:
            if not hwnd:
                gui.EnumWindows(find,handles)
                if len(handles)>1:
                    hwnd=handles[1]
            if hwnd and green(rgb(hwnd,.25,.5)) and green(rgb(hwnd,.5,.02)):
                break
            time.sleep(.003)
        else:
            print(mode,"Sin detección",p.poll(),gui.GetWindowText(hwnd) if hwnd else "",rgb(hwnd,.25,.5) if hwnd else "",flush=True)
            return
        elapsed=round((clock()-start)*1000)
        time.sleep(.3)
        r,g,b=rgb(hwnd,.595,.5)
        overlay=b>145 and r>65 and g<100 and b>r
        _,_,w,h=gui.GetClientRect(hwnd)
        l,t,right,bottom=gui.GetWindowRect(hwnd)
        title=gui.GetWindowText(hwnd)
        point=gui.ClientToScreen(hwnd,(w//2,h//2))
        target=gui.WindowFromPoint(point)
        button="cubierto"

        if target==hwnd and overlay:
            button="sin respuesta"

            old=gui.GetCursorPos()
            ctypes.windll.user32.SetCursorPos(*point)
            pos=(h//2 << 16) | (w//2)
            for message,flags in [(512,0),(513,1),(514,0)]*2:
                pos+=1
                gui.SendMessage(hwnd,512,0,pos)
                gui.SendMessage(hwnd,message,flags,pos)
                time.sleep(.15)

                if message==514 and "pausa" in gui.GetWindowText(hwnd):
                    button="pausa"
            ctypes.windll.user32.SetCursorPos(*old)
            old=None
            if button=="pausa" and "Reproduciendo" in gui.GetWindowText(hwnd):
                button="pausa+reanudar"
        sizes=[]
        for width,height in [(640,480),(960,540),(720,405)]:
            ts=clock()
            gui.SetWindowPos(hwnd,0,120,120,width+right-l-w,height+bottom-t-h,0x14)
            time.sleep(.03)
            while clock()-ts<1:
                if gui.GetClientRect(hwnd)[2:]==(width,height) and all(green(rgb(hwnd,x,y)) for x,y in [(.25,.5),(.98,.5),(.5,.14 if height==480 else .02)]) and (height!=480 or max(rgb(hwnd,.5,.03))<30):
                    break
                time.sleep(.005)
            else:
                sizes.append("fallo")
                continue
            sizes.append(str(round((clock()-ts)*1000)))
        print(mode,elapsed,overlay,(r,g,b),sizes,button,title,flush=True)
    finally:
        if old:
            ctypes.windll.user32.SetCursorPos(*old)
        if hwnd and gui.IsWindow(hwnd):
            gui.PostMessage(hwnd,0x10,0,0)
        try:
            out=p.communicate(timeout=3)[0]
        except subprocess.TimeoutExpired:
            p.kill()
            out=p.communicate()[0]
            print("Tiempo de cierre excedido")
        if p.returncode or not hwnd:
            print(p.returncode,out.decode(errors="replace"))
        time.sleep(.25)
try:
    for mode in sys.argv[1:] or ["gl","wid","wid","gl"]*3:
        run(mode)
finally:
    gui.ReleaseDC(0,dc)

