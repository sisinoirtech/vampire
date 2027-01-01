import numpy as np, math
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as nd
O='../interfaz/'; rng=np.random.default_rng(2)
def sin_fondo(f,sz,ver=.93):
    c=np.asarray(Image.open(f).convert('RGB').resize(sz,Image.LANCZOS)).astype(np.float32)/255; b=(c.min(2)>ver); l,n=nd.label(b); t=np.unique(np.r_[l[0],l[-1],l[:,0],l[:,-1]]); z=(c.min(2)>.90)&(c.max(2)-c.min(2)<.04); l2,k2=nd.label(z); s2=nd.sum(z,l2,range(1,k2+1)); m=~np.isin(l,t[t>0])&~np.isin(l2,[i+1 for i,s_ in enumerate(s2) if s_>60]); a=nd.gaussian_filter(nd.binary_erosion(m,iterations=2).astype(float),1); return Image.fromarray((np.dstack([c,a])*255).astype(np.uint8),'RGBA')
def retrato(im,caja,n,tono=(74,62,50)):
    p=im.crop(caja).resize((256,256),Image.LANCZOS); yy,xx=np.mgrid[0:256,0:256]; d=np.hypot(xx-128,yy-110)/170; f=np.dstack([np.full((256,256),t)*(1.25-.85*d) for t in tono]).clip(0,255).astype(np.uint8); f=Image.fromarray(f).convert('RGBA'); f.alpha_composite(p); f.convert('RGB').save(O+n+'.jpg',quality=92)
for n,c,t in (('obrero',(590,150,910,470),(96,78,52)),('guerrera',(590,150,910,470),(110,60,44)),('rival',(580,110,920,450),(44,58,82))): retrato(sin_fondo(f'img/{n}.jpg',(1500,2000)),c,'retrato_'+n,t)
retrato(sin_fondo('img/mamut.jpg',(2000,1500)),(480,140,1130,790),'retrato_mamut',(70,80,62))
casa=Image.open('sal/casa.png').convert('RGBA'); retrato(casa.resize((2000,1500)),(120,120,1880,1480) ,'retrato_casa',(92,98,72))
def icono(im,caja,n,s=128):
    p=im.crop(caja); a=np.asarray(p)[...,3]>40; l,k=nd.label(a); b=l==(1+int(np.argmax(nd.sum(a,l,range(1,k+1))))) if k else a; q=np.asarray(p).copy(); q[...,3]=np.where(nd.binary_dilation(b,iterations=2),q[...,3],0); p=Image.fromarray(q); p=p.crop(p.getbbox()); r=(s-14)/max(p.size); p=p.resize((int(p.width*r),int(p.height*r)),Image.LANCZOS); o=Image.new('RGBA',(s,s)); at=((s-p.width)//2,(s-p.height)//2)
    so=Image.new('RGBA',(s,s)); so.paste((0,0,0,255),at,p.getchannel('A')); o.alpha_composite(so.filter(ImageFilter.GaussianBlur(4))); o.alpha_composite(p,at); o.save(O+n+'.png')
g=Image.open('img/casa.jpg').convert('RGB').resize((2000,1500),Image.LANCZOS)
# madera: el montón de leños de la casa
c=np.asarray(g.crop((535,1105,745,1235))).astype(float)/255; m=~((c.min(2)>.55)&(c.max(2)-c.min(2)<.12)); pol=Image.new('L',(210,130)); ImageDraw.Draw(pol).polygon([(6,82),(70,10),(115,8),(170,30),(172,70),(135,122),(95,122)],fill=255); a=(np.asarray(pol)>0)&m; icono(Image.fromarray((np.dstack([c,a])*255).astype(np.uint8),'RGBA'),(0,0,210,130),'madera')
# comida: frutas rojas con una hoja
s=256; im=Image.new('RGBA',(s,s)); d=ImageDraw.Draw(im)
for x,y,r in ((95,150,46),(165,150,46),(130,92,46)):
    for k in range(r,0,-1): t=1-k/r; d.ellipse((x-k-t*10,y-k-t*12,x+k-t*10,y+k-t*12),fill=(int(120+120*t),int(16+40*t),int(22+34*t),255))
    d.ellipse((x-22,y-28,x-8,y-15),fill=(255,214,204,230))
d.polygon([(130,52),(180,14),(222,30),(190,66),(150,66)],fill=(86,122,48,255)); d.line([(132,54),(208,32)],fill=(58,86,34,255),width=5); icono(im,(0,0,s,s),'comida')
ro=Image.open('img/roca.jpg').convert('RGB')
im=Image.new('L',(256,256)); ImageDraw.Draw(im).polygon([(70,232),(58,120),(74,34),(116,16),(176,30),(196,120),(188,234)],fill=255); im=im.filter(ImageFilter.GaussianBlur(3)); t=np.asarray(ro.crop((0,0,512,512)).resize((256,256))).astype(float); xx=np.linspace(1.35,.62,256)[None,:,None]; p=Image.fromarray(np.dstack([(t*xx).clip(0,255),np.asarray(im)]).astype(np.uint8),'RGBA'); icono(p,(0,0,256,256),'piedra')
def figura(n,fn,c): icono(sin_fondo(f'img/{fn}.jpg',(1500,2000)),c,n)
figura('gente','obrero',(590,150,910,520))
# pieza del marcador: pie y dintel
for n,w,h in (('pie',44,120),('dintel',132,38)):
    m=Image.new('L',(w*2,h*2)); ImageDraw.Draw(m).rounded_rectangle((3,3,w*2-4,h*2-4),16,fill=255); t=np.asarray(ro.crop((100,200,100+w*3,200+h*3)).resize((w*2,h*2))).astype(float); sh=np.linspace(1.35,.75,w*2)[None,:,None]; Image.fromarray(np.dstack([(t*sh).clip(0,255),np.asarray(m.filter(ImageFilter.GaussianBlur(1.2)))]).astype(np.uint8),'RGBA').resize((w,h),Image.LANCZOS).save(O+n+'.png')
# panel de cuero cosido, para estirar por los bordes
cu=np.asarray(Image.open('sal/campamento.jpg').convert('RGB').crop((40,40,480,480)).resize((256,256),Image.LANCZOS)).astype(float); l=nd.gaussian_filter(cu,(30,30,0)); cu=(cu-l)*.35+np.array([44,33,25]); m=Image.new('L',(256,256)); ImageDraw.Draw(m).rounded_rectangle((2,2,253,253),22,fill=255); im=Image.fromarray(np.dstack([cu.clip(0,255),np.asarray(m.filter(ImageFilter.GaussianBlur(1)))*.94]).astype(np.uint8),'RGBA'); d=ImageDraw.Draw(im); d.rounded_rectangle((3,3,252,252),21,outline=(20,14,10,255),width=4); d.rounded_rectangle((8,8,247,247),17,outline=(112,86,58,255),width=2)
for k in range(28,232,17):
    for a in (((k,13),(k+9,13)),((k,242),(k+9,242)),((13,k),(13,k+9)),((242,k),(242,k+9))): d.line(a,fill=(196,170,126,235),width=3)
im.save(O+'panel.png')
for n in ('sol',):
    im=Image.new('RGBA',(256,256)); d=ImageDraw.Draw(im)
    for k in range(12): a=k*math.pi/6; d.polygon([(128+math.cos(a-.13)*78,128+math.sin(a-.13)*78),(128+math.cos(a+.13)*78,128+math.sin(a+.13)*78),(128+math.cos(a)*118,128+math.sin(a)*118)],fill=(246,182,72,255))
    for k in range(66,0,-1): t=1-k/66; d.ellipse((128-k,128-k,128+k,128+k),fill=(255,int(176+60*t),int(64+110*t),255))
    im.resize((96,96),Image.LANCZOS).save(O+n+'.png')
