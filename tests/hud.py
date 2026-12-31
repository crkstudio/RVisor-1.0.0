from fotos import *
import win32ui,win32con
def shot(h,name):
    _,_,w,b=gui.GetClientRect(h)
    hdc=gui.GetDC(h)
    dc=win32ui.CreateDCFromHandle(hdc)
    mem=dc.CreateCompatibleDC()
    bmp=win32ui.CreateBitmap()
    bmp.CreateCompatibleBitmap(dc,w,b)
    mem.SelectObject(bmp)
    mem.BitBlt((0,0),(w,b),dc,(0,0),win32con.SRCCOPY)
    img=Image.frombuffer('RGB',(w,b),bmp.GetBitmapBits(True),'raw','BGRX',0,1)
    img.save('vendor/'+name+'.png')
    mem.DeleteDC()
    gui.DeleteObject(bmp.GetHandle())

    gui.ReleaseDC(h,hdc)
    return img
def click(h,x,y):
    original=gui.GetCursorPos()
    if gui.GetForegroundWindow()==h:
        ctypes.windll.user32.SetCursorPos(*gui.ClientToScreen(h,(x,y)))
    for msg,flags in ((512,0),(513,1),(514,0)):
        x+=1
        pos=(y<<16)|x
        gui.SendMessage(h,512,0,pos)
        gui.SendMessage(h,msg,flags,pos)
        time.sleep(.14)
    if gui.GetForegroundWindow()==h:
        ctypes.windll.user32.SetCursorPos(*original)
if __name__=="__main__":
    for file in [folder/'niño 1.jpg',Path('vendor/videos/test.mp4').resolve()]:
        p,h,t=launch(file)
        try:
            time.sleep(1.2)
            shot(h,file.suffix[1:])
            if file.suffix=='.jpg':
                click(h,40,300)
                print("inicio",gui.GetWindowText(h))
                click(h,920,300)
                print("siguiente",gui.GetWindowText(h))
                click(h,590,556)
                time.sleep(.2)
                shot(h,'rotada')
            else:
                click(h,151,556)
                time.sleep(.3)
                shot(h,'pausa')
                time.sleep(2.4)
                shot(h,'oculto')
                click(h,918,300)
                time.sleep(.5)
                print("siguiente",gui.GetWindowText(h))
        finally:
            close(p,h)


