# Texturas que se repiten sin costura, y ramas con hojas recortadas de los árboles.
import numpy as np, os
from PIL import Image
from scipy import ndimage as nd
A='../arte/'; g=nd.gaussian_filter
def calza(f,o,claro=1.0,rel=0,n=150):
    p=np.asarray(Image.open(f'img/{f}.jpg').convert('RGB').resize((1400,1400),Image.LANCZOS)).astype(np.float32)
    for eje in (0,1):
        p=np.swapaxes(p,0,eje); L=len(p); w=np.linspace(0,1,n)[:,None,None]; q=p[:L-n].copy(); q[:n]=p[L-n:]*(1-w)+p[:n]*w; p=np.swapaxes(q,0,eje)
    im=Image.fromarray((p*claro).clip(0,255).astype(np.uint8)).resize((1024,1024),Image.LANCZOS); im.save(A+o+'.jpg',quality=90)
    if rel:
        a=g(np.asarray(im.convert('L')).astype(float)/255,1.2,mode='wrap'); gy=np.roll(a,-1,0)-np.roll(a,1,0); gx=np.roll(a,-1,1)-np.roll(a,1,1); N=np.dstack([-gx*rel,gy*rel,np.ones_like(a)]); N/=np.linalg.norm(N,axis=2,keepdims=True); Image.fromarray(((N*.5+.5)*255).astype(np.uint8)).save(A+o+'_relieve.jpg',quality=88)
calza('pasto','pasto_t'); calza('h_tierra','tierra',1.35); calza('h_roca','roca',1.18,5); calza('h_bosque','bosque',.95)
def rama(f,caja,o,sem,s=512,claro=1.15):
    im=Image.open(f'img/{f}.jpg').convert('RGB').resize((1500,2000),Image.LANCZOS).crop(caja).resize((s,s),Image.LANCZOS); c=np.asarray(im).astype(np.float32)/255; rng=np.random.default_rng(sem)
    fondo=(c.min(2)>.80)&(c.max(2)-c.min(2)<.09); l=c.mean(2); det=(l-g(l,14))/max(.02,l.std()); yy,xx=np.mgrid[0:s,0:s]/(s-1)*2-1; r=np.hypot(xx,yy); b=g(rng.standard_normal((s,s)),26); b/=b.std()
    m=(.80-r)+.13*b+.10*det.clip(-1.6,1.6); a=(m>0)&~nd.binary_dilation(fondo,iterations=2); a=nd.binary_opening(a,iterations=1); i=nd.distance_transform_edt(fondo,return_distances=False,return_indices=True); c=c[i[0],i[1]]; c=(c*claro).clip(0,1)
    Image.fromarray((np.dstack([c,g(a.astype(float),.7)])*255).astype(np.uint8),'RGBA').resize((256,256),Image.LANCZOS).save(A+o+'.png')
rama('roble',(330,560,830,1060),'hojas_roble',1); rama('pino',(600,290,930,620),'hojas_pino',4,claro=1.2); rama('abedul',(360,720,760,1120),'hojas_abedul',3)
def corteza(f,caja,o):
    p=np.asarray(Image.open(f'img/{f}.jpg').convert('RGB').resize((1500,2000),Image.LANCZOS).crop(caja).resize((128,256),Image.LANCZOS)).astype(np.float32); p=np.concatenate([p,p[:,::-1]],1); p=np.concatenate([p,p[::-1]],0); Image.fromarray((p*1.25).clip(0,255).astype(np.uint8)).save(A+o+'.jpg',quality=90)
corteza('roble',(718,1490,802,1575),'corteza_roble'); corteza('pino',(712,1500,800,1680),'corteza_pino'); corteza('abedul',(738,1040,772,1120),'corteza_abedul')
