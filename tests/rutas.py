from fotos import *
root=Path('vendor/larga').resolve()
folder=root/('á'*100)/('z'*99)/('ñ'*45)
folder.mkdir(parents=True,exist_ok=True)
file=folder/'foto de prueba.jpg'
im=Image.new("RGB",(320,180),(221,52,75))
ex=Image.Exif()
ex[274]=6
im.save(file,exif=ex)
p,h,t=launch(file)
try:
    print('longitud',len(str(file)),wait(h,t,(221,52,75)))
    print('orientación',pixel(h,.5,.72),pixel(h,.64,.5))
    assert pixel(h,.5,.72)[0]>200 and pixel(h,.64,.5)[0]<50
    key(h,82)
    time.sleep(.25)
    print('rotación',pixel(h,.5,.72),pixel(h,.64,.5))
    assert pixel(h,.5,.72)[0]<50 and pixel(h,.64,.5)[0]>200
finally:
    close(p,h)
