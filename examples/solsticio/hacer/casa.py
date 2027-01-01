# La casa: formas simples en Blender con el dibujo proyectado desde la misma cámara del
# juego. Lo que rodea a la casa son recortes parados en su lugar.
import bpy, math, os, numpy as np
from PIL import Image
from scipy import ndimage as nd
D=os.path.dirname(os.path.abspath(__file__))+'/'; P=math.radians(38); SP,CP=math.sin(P),math.cos(P)
c=np.asarray(Image.open(D+'img/casa.jpg').convert('RGB').resize((2000,1500),Image.LANCZOS)).astype(np.float32)/255
blanco=(c.min(2)>.74)&((c.max(2)-c.min(2))<.055); l,k=nd.label(blanco); sz=nd.sum(blanco,l,range(1,k+1)); fuera=np.isin(l,[i+1 for i,s in enumerate(sz) if s>45])
m=~fuera; m=nd.binary_opening(m,iterations=1); l,k=nd.label(m); sz=nd.sum(m,l,range(1,k+1)); m=np.isin(l,[i+1 for i,s in enumerate(sz) if s>160])
d=nd.binary_erosion(m,iterations=2); i=nd.distance_transform_edt(~d,return_distances=False,return_indices=True); col=np.where(d[...,None],c,c[i[0],i[1]])
# La puerta está oscura por dentro.
hueco=np.zeros(m.shape,bool); hueco[880:1180,1200:1385]=True; claro=(c.max(2)-c.min(2)<.10)&(c.min(2)>.42); col=np.where((hueco&(~d|nd.binary_dilation(claro,iterations=3)))[...,None],np.array([.10,.07,.05]),col)
# El borde del techo, sin el blanco de atrás.
borde=~nd.binary_erosion(nd.binary_fill_holes(m),iterations=5); i2=nd.distance_transform_edt(borde,return_distances=False,return_indices=True); arriba=np.zeros(m.shape,bool); arriba[:640]=True; col=np.where((borde&arriba)[...,None],col[i2[0],i2[1]],col)
alfa=nd.gaussian_filter(d.astype(np.float32),.8); Image.fromarray((np.dstack([col,np.ones(m.shape)])*255).clip(0,255).astype(np.uint8)[...,:3]).save(D+'sal/casa.jpg',quality=92); Image.fromarray((np.dstack([col,alfa])*255).clip(0,255).astype(np.uint8),'RGBA').save(D+'sal/casa.png')
CX,Y0=985,845; K=104.0   # puntos por metro
def uv(x,y,z): # x derecha, y hacia la cámara, z arriba (metros)
    return ((CX+x*K)/2000, 1-(Y0-z*K*CP+y*K*SP)/1500)
bpy.ops.wm.read_factory_settings(use_empty=True)
V=[];U=[];F=[];N=[]
def vuelta(perfil,lados=72,techo=False):
    b=len(V); n=len(perfil)
    for j in range(lados+1):
        a=2*math.pi*j/lados; s,co=math.sin(a),math.cos(a)
        for r,z in perfil:
            x,y=r*s,r*co; V.append((x,-y,z))
            # Atrás no llega el dibujo: se refleja el frente.
            U.append(uv(x*(.97 if techo else 1),abs(y)*(.96 if techo else 1),z))
    for j in range(lados):
        for i in range(n-1):
            a=b+j*n+i; F.append((a,a+1,a+n+1,a+n))
# pared y techo, con las capas de paja
vuelta([(6.02,0),(6.0,1.5),(5.95,3.7)])
techo=[(6.05,3.2),(6.38,3.34)]
for t in np.linspace(0,1,26): 
    r=6.38-(6.38-1.25)*t; z=3.42+ (6.72-3.42)*(t**.92)+.055*abs(math.sin(t*math.pi*6)); techo.append((r,z))
vuelta(techo+[(1.0,6.55),(.95,6.0)],techo=True)
# Los colmillos: tubos de verdad, con su dibujo.
def colmillo(pts,base,r0,r1):
    pr=(base-Y0)/(K*SP); P3=[]; n=18
    q=np.array(pts,float); s=np.concatenate([[0],np.cumsum(np.hypot(*np.diff(q,axis=0).T))]); s/=s[-1]
    from scipy.interpolate import CubicSpline
    fx,fy=CubicSpline(s,q[:,0]),CubicSpline(s,q[:,1]); b=len(V)
    for i in range(n):
        u=i/(n-1); x,y=float(fx(u)),float(fy(u)); dx,dy=float(fx(u,1)),float(fy(u,1)); L=math.hypot(dx,dy); nx,ny=-dy/L,dx/L; rr=r0+(r1-r0)*u
        for j in range(9):
            a=2*math.pi*j/8; e=math.cos(a)*rr; h=math.sin(a)*rr; X,Y=x+nx*e,y+ny*e; yy=pr+h/K-(u**2)*.35
            z=(Y0-Y+ yy*K*SP)/(K*CP); V.append(((X-CX)/K,-yy,z)); U.append((min(max(x+nx*e*.86,0),1999)/2000,1-(y+ny*e*.86)/1500))
    for i in range(n-1):
        for j in range(8): a=b+i*9+j; F.append((a,a+1,a+10,a+9))
colmillo([(1180,1205),(1136,1060),(1150,915),(1205,800),(1278,733)],1238,34,7)
colmillo([(1478,1108),(1503,985),(1492,860),(1432,765),(1348,714)],1140,32,7)
me=bpy.data.meshes.new('cuerpo'); me.from_pydata(V,[],F); u=me.uv_layers.new(name='UV')
for q in me.loops: u.data[q.index].uv=U[q.vertex_index]
for p in me.polygons: p.use_smooth=True
o=bpy.data.objects.new('cuerpo',me); bpy.context.collection.objects.link(o)
# ---- alrededor: recortes parados ----
V2=[];U2=[];F2=[]
def recorte(x0,y0,x1,y1,base):
    # base: la altura del dibujo (punto de abajo) donde toca el suelo.
    prof=(base-Y0)/(K*SP); b=len(V2)
    for x,y in ((x0,y1),(x1,y1),(x1,y0),(x0,y0)):
        z=(base-y)/(K*CP); V2.append(((x-CX)/K,-prof,z)); U2.append((x/2000,1-y/1500))
    F2.append((b,b+1,b+2,b+3))
for r in [(205,665,415,985,900),(280,800,455,1150,1080),(475,935,590,1185,1165),(535,1105,745,1235,1195),(685,940,800,1275,1215),(780,1150,890,1275,1250),(840,1225,985,1345,1318),(900,1085,1125,1320,1262),(1120,1165,1240,1262,1240),(1398,1085,1522,1165,1140),(1495,985,1595,1140,1118),(1585,780,1825,1120,1062),(1600,585,1775,960,880),(1505,1100,1685,1195,1180)]: recorte(*r)
mc=bpy.data.meshes.new('cosas'); mc.from_pydata(V2,[],F2); u=mc.uv_layers.new(name='UV')
for q in mc.loops: u.data[q.index].uv=U2[q.vertex_index]
oc=bpy.data.objects.new('cosas',mc); bpy.context.collection.objects.link(oc)
mat=bpy.data.materials.new('casa'); mat.use_nodes=True; b=[x for x in mat.node_tree.nodes if x.type=='BSDF_PRINCIPLED'][0]; t=mat.node_tree.nodes.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(D+'sal/casa.png'); mat.node_tree.links.new(t.outputs[0],b.inputs['Base Color']); b.inputs['Roughness'].default_value=.95
for x in (me,mc): x.materials.append(mat)
bpy.ops.export_scene.gltf(filepath=D+'sal/casa.glb',export_format='GLB',export_yup=True,export_materials='NONE')
print('LISTO casa',len(V),os.path.getsize(D+'sal/casa.glb')//1024,'KB')
