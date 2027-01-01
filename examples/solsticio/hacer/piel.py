# Prepara la textura de cada persona: frente a la izquierda y espalda a la derecha, sin
# fondo blanco en los bordes. Deja también las medidas del cuerpo.
import numpy as np, sys, json, os
from PIL import Image
from scipy import ndimage as nd
D=os.path.dirname(os.path.abspath(__file__))+'/'
def lee(f):
    c=np.asarray(Image.open(f).convert('RGB').resize((1500,2000),Image.LANCZOS)).astype(np.float32)/255
    fondo=c.min(2)>.93; l,n=nd.label(fondo); t=np.unique(np.concatenate([l[0],l[-1],l[:,0],l[:,-1]])); t=t[t>0]
    fuera=np.isin(l,t); m=~fuera
    m=nd.binary_opening(m,iterations=2); l,n=nd.label(m); s=nd.sum(m,l,range(1,n+1)); m=l==(1+int(np.argmax(s)))
    return c,nd.binary_fill_holes(m)
def sangra(c,m,r=3):
    d=nd.binary_erosion(m,iterations=r); i=nd.distance_transform_edt(~d,return_distances=False,return_indices=True); return np.where(d[...,None],c,c[i[0],i[1]])
def corridas(m,eje,i,desde,hasta):
    v=m[i,desde:hasta] if eje=='f' else m[desde:hasta,i]
    k=np.nonzero(v)[0]; return (desde+k[0],desde+k[-1]) if len(k) else None
def hace(n):
    c,m=lee(D+f'img/{n}.jpg'); f=sangra(c,m)
    if os.path.exists(D+f'img/{n}_atras.jpg'):
        c2,m2=lee(D+f'img/{n}_atras.jpg'); e=sangra(c2,m2)[:,::-1]
    else:
        # Mientras no haya dibujo de la espalda: la misma ropa, sin cara, sin collar.
        e=f.copy(); rng=np.random.default_rng(3)
        def parche(y0,y1,x0,x1,sy,sx,h,w):
            p=f[sy:sy+h,sx:sx+w]; p=np.concatenate([p,p[::-1]],0); p=np.concatenate([p,p[:,::-1]],1)
            H,W=y1-y0,x1-x0; t=np.tile(p,(H//p.shape[0]+1,W//p.shape[1]+1,1))[:H,:W]
            a=np.ones((H,W),np.float32); b=24; a=np.minimum(a,np.minimum(np.arange(W)[None]/b,np.arange(W)[::-1][None]/b)); a=np.minimum(a,np.minimum(np.arange(H)[:,None]/b,np.arange(H)[::-1][:,None]/b)).clip(0,1)[...,None]
            e[y0:y1,x0:x1]=e[y0:y1,x0:x1]*(1-a)+t*a
        def mechones(y0,y1,x0,x1,col):
            H,W=y1-y0,x1-x0; r=nd.gaussian_filter(rng.standard_normal((H,W)),(38,1.3)); r/=r.std(); r2=nd.gaussian_filter(rng.standard_normal((H,W)),(60,9)); r2/=r2.std()
            t=np.array(col)[None,None]*(1+.30*r+.16*r2)[...,None]; xx=np.abs(np.linspace(-1,1,W))[None]; yy=np.linspace(0,1,H)[:,None]
            a=np.clip((1.02-xx-.35*np.clip((yy-.72)/.28,0,1)+nd.gaussian_filter(rng.standard_normal((1,W)),(0,4))*.5)/.10,0,1)*np.clip((1-yy+nd.gaussian_filter(rng.standard_normal((1,W)),(0,5))*.25)/.10,0,1)
            e[y0:y1,x0:x1]=e[y0:y1,x0:x1]*(1-a[...,None])+t.clip(0,1)*a[...,None]
        cab=dict(obrero=(150,640,650,850),guerrera=(150,650,655,845),rival=(100,760,590,910))[n]; pelo=dict(obrero=(.20,.15,.12),guerrera=(.17,.125,.10),rival=(.19,.175,.17))[n]
        ropa=dict(obrero=(700,612,120,60),guerrera=(700,628,60,52),rival=(700,610,120,60))[n]
        parche(470,900,585,915,*ropa); falda=dict(obrero=(1000,700,120,130),guerrera=(1010,705,110,125),rival=(1010,712,120,125))[n]; parche(900,1200,540,960,*falda); mechones(*cab,pelo)
    a=np.concatenate([f,e],1); im=Image.fromarray((a*255).clip(0,255).astype(np.uint8)).resize((2048,1365),Image.LANCZOS)
    # El dibujo ya trae sombras: se aclaran para que mande la luz del juego.
    x=np.asarray(im).astype(np.float32)/255; l=x.mean(2); s=nd.gaussian_filter(l,40); x=x*(1+.35*((.36/np.maximum(s,.12)).clip(.7,1.5)-1))[...,None]; x=x.clip(0,1)**.60; x=x.mean(2,keepdims=True)+(x-x.mean(2,keepdims=True))*1.35; im=Image.fromarray((x*255).clip(0,255).astype(np.uint8)); im.save(D+f'sal/{n}.jpg',quality=92)
    g=nd.gaussian_filter(l,1.0); gy,gx=np.gradient(g); k=5; N=np.dstack([-gx*k,gy*k,np.ones_like(g)]); N/=np.linalg.norm(N,axis=2,keepdims=True); Image.fromarray(((N*.5+.5)*255).astype(np.uint8)).save(D+f'sal/{n}_relieve.jpg',quality=88)
    cx=750
    def filas(y0,y1,x0,x1): return [(y,)+(corridas(m,'f',y,x0,x1) or (0,0)) for y in range(y0,y1)]
    def cols(x0,x1,y0,y1): return [(x,)+(corridas(m,'c',x,y0,y1) or (0,0)) for x in range(x0,x1)]
    ar=int(np.nonzero(m.any(1))[0][0]); ab=int(np.nonzero(m.any(1))[0][-1]); iz=int(np.nonzero(m.any(0))[0][0]); de=int(np.nonzero(m.any(0))[0][-1])
    json.dump(dict(arriba=ar,abajo=ab,izq=iz,der=de,cabeza=filas(ar,475,560,940),torso=filas(600,1262,470,1030),pierna_i=filas(1200,ab+1,480,cx),pierna_d=filas(1200,ab+1,cx,1020),brazo_i=cols(iz,640,430,640),brazo_d=cols(860,de+1,430,640)),open(D+f'sal/{n}.json','w'),default=int)
    print(n,ar,ab,iz,de)
os.makedirs(D+'sal',exist_ok=True)
for n in ['obrero','guerrera','rival']: hace(n)
