# Un campamento de pieles: tres tiendas, lanzas clavadas y una fogata.
import bpy, math, os, numpy as np
from PIL import Image
D=os.path.dirname(os.path.abspath(__file__))+'/'; rng=np.random.default_rng(4)
o=Image.open(D+'img/obrero.jpg').convert('RGB').resize((1500,2000),Image.LANCZOS); p=np.asarray(o.crop((622,640,880,830)).resize((512,512),Image.LANCZOS)).astype(float)
p=np.concatenate([p,p[:,::-1]],1); q=np.asarray(Image.open(D+'img/casa.jpg').convert('RGB').resize((2000,1500)).crop((1232,900,1350,1040)).resize((1024,512),Image.LANCZOS)).astype(float)
t=np.concatenate([p*1.15,q*1.25],0).clip(0,255); w=np.zeros((1024,256,3)); yy,xx=np.mgrid[0:1024,0:256]; b=.5+.22*np.sin(xx*.35+2*np.sin(yy*.013))+.18*rng.standard_normal((1,256)).repeat(1024,0)*.6; w[:]=np.array([118,86,58])[None,None]*(.65+.6*b[...,None]); Image.fromarray(np.concatenate([t,w.clip(0,255)],1).astype(np.uint8)).save(D+'sal/campamento.jpg',quality=90)
V=[];U=[];F=[]
def palo(a,b,r0,r1=None,uv=(.82,.98)):
    a,b=np.array(a,float),np.array(b,float); r1=r0 if r1 is None else r1; d=(b-a)/np.linalg.norm(b-a); n=np.cross(d,(.3,.2,1)); n/=np.linalg.norm(n); m=np.cross(d,n); o=len(V)
    for k,(c,r) in enumerate(((a,r0),(b,r1))):
        for j in range(7):
            g=2*math.pi*j/6; V.append(tuple(c+(n*math.cos(g)+m*math.sin(g))*r)); U.append((uv[0]+(uv[1]-uv[0])*j/6,k))
    for j in range(6): F.append((o+j,o+j+1,o+j+8,o+j+7))
def tienda(cx,cy,R,H,giro,piel):
    o=len(V); L=28; N=9
    for i in range(N):
        t=i/(N-1); 
        for j in range(L+1):
            a=giro+2*math.pi*j/L; cu=abs(math.sin(a*4.5)); r=R*(1-t)**.92*(1-.10*cu*(4*t*(1-t)))+.10; puerta=max(0,1-abs(((a-giro-math.pi/2*3+math.pi)%(2*math.pi))-math.pi)/.34)*max(0,1-t*1.9)
            r*=1-.34*puerta; V.append((cx+math.cos(a)*r,cy+math.sin(a)*r,t*H)); U.append(((j/L*1.7%1)*.78 if False else .01+.77*abs((j/L*3)%2-1),(.52 if piel else .02)+t*.46))
    for i in range(N-1):
        for j in range(L): a=o+i*(L+1)+j; F.append((a,a+1,a+L+2,a+L+1))
    for k in range(9): a=giro+k*.698; palo((cx+math.cos(a)*R*.97,cy+math.sin(a)*R*.97,0),(cx-math.cos(a)*.38,cy-math.sin(a)*.38,H*1.13),.05,.035)
tienda(-1.25,1.0,1.9,3.1,.3,1); tienda(1.55,.7,1.65,2.7,-.5,0); tienda(.1,2.3,1.5,2.4,.9,1)
for k in range(7):
    x=-2.6+k*.32; palo((x,-1.7+rng.uniform(-.1,.1),0),(x+rng.uniform(-.14,.14),-1.9,2.1+rng.uniform(-.2,.3)),.028); palo((x,-1.9,2.1),(x,-1.9,2.45),.05,.005,(.02,.1))
palo((-2.8,-1.75,1.0),(-.5,-1.75,1.0),.05)
for s in (1.0,2.6): palo((s,-1.6,0),(s,-1.6,1.7),.06)
palo((.8,-1.6,1.6),(2.8,-1.6,1.6),.05); o=len(V); V+= [(1.1,-1.62,1.58),(2.5,-1.62,1.58),(2.35,-1.5,.55),(1.25,-1.5,.5)]; U+=[(.05,.95),(.7,.95),(.7,.55),(.05,.55)]; F.append((o,o+1,o+2,o+3))
bpy.ops.wm.read_factory_settings(use_empty=True); me=bpy.data.meshes.new('campamento'); me.from_pydata(V,[],F); u=me.uv_layers.new(name='UV')
for l in me.loops: u.data[l.index].uv=U[l.vertex_index]
for f in me.polygons: f.use_smooth=True
ob=bpy.data.objects.new('campamento',me); bpy.context.collection.objects.link(ob)
bpy.ops.export_scene.gltf(filepath=D+'sal/campamento.glb',export_format='GLB',export_materials='NONE'); print('LISTO campamento',len(V))
