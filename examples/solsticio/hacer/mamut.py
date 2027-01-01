# El mamut: la foto de costado inflada por partes, con esqueleto y animaciones.
import bpy, math, os, numpy as np, collections
from PIL import Image
from scipy import ndimage as nd
from scipy.ndimage import gaussian_filter1d as suave
from mathutils import Quaternion
D=os.path.dirname(os.path.abspath(__file__))+'/'; PX=345.0; CX=1130
c=np.asarray(Image.open(D+'img/mamut_atras.jpg').convert('RGB').resize((2000,1500),Image.LANCZOS)).astype(np.float32)/255
m=~((c.min(2)>.70)&((c.max(2)-c.min(2))<.07)); m=nd.binary_opening(m,iterations=3); l,n=nd.label(m); m=l==(1+int(np.argmax(nd.sum(m,l,range(1,n+1)))))
i=nd.distance_transform_edt(~nd.binary_erosion(m,iterations=16),return_distances=False,return_indices=True); s=c[i[0],i[1]]
# El lomo se ve desde arriba: más pelo y un poco de luz.
s=s.clip(0,1)**.80; Image.fromarray((s*255).astype(np.uint8)).resize((1400,1050),Image.LANCZOS).save(D+'sal/mamut.jpg',quality=90)
g=nd.gaussian_filter(np.asarray(Image.open(D+'sal/mamut.jpg').convert('L')).astype(float)/255,1); gy,gx=np.gradient(g); N=np.dstack([-gx*5,gy*5,np.ones_like(g)]); N/=np.linalg.norm(N,axis=2,keepdims=True); Image.fromarray(((N*.5+.5)*255).astype(np.uint8)).save(D+'sal/mamut_relieve.jpg',quality=88)
V=[];U=[];F=[];W=[]
def run(eje,k,a,b):
    v=m[k,a:b] if eje=='f' else m[a:b,k]; q=np.nonzero(v)[0]; return (k,a+q[0],a+q[-1]) if len(q) else (k,0,0)
def tubo(R,eje,prof,peso,paso,liso,lado=0,piso=None,lados=18,tapa=(1,1),sube=0):
    f=np.array([r for r in R if r[2]>r[1]+6],float); f[:,1]=suave(f[:,1],liso,mode='nearest'); f[:,2]=suave(f[:,2],liso,mode='nearest'); f=f[np.unique(np.r_[np.arange(0,len(f),paso),len(f)-1])]; o=len(V)
    q=lados+1
    for t,(k,a,b) in enumerate(f):
        ce,w=(a+b)/2,(b-a)/2; d=prof(k,w,t/(len(f)-1))
        for j in range(q):
            an=2*math.pi*j/lados; e=math.cos(an)*w; h=math.sin(an)*d
            if eje=='c': x,y=k,ce+e
            else: x,y=ce+e,k
            z=(1365-y)/PX if piso is None else (piso-y)/PX*(1365-900)/(piso-900)
            V.append((h/PX+lado,(x-CX)/PX,z+sube)); uu,vv=(x,ce+e*.94) if eje=='c' else (ce+e*.94,y); U.append((uu/2000,1-vv/1500)); W.append(peso(x,y,lado))
    for t in range(len(f)-1):
        for j in range(lados): a=o+t*q+j; F.append((a,a+1,a+q+1,a+q))
    for fin,si in ((0,tapa[0]),(len(f)-1,tapa[1])):
        if si:
            p=o+fin*q; V.append(tuple(np.mean(V[p:p+lados],0))); U.append(tuple(np.mean(U[p:p+lados],0))); W.append(W[p]); z=len(V)-1
            for j in range(lados): F.append((p+j,p+j+1,z))
mz=lambda v,a,b:(lambda t:t*t*(3-2*t))(max(0,min(1,(v-a)/(b-a))))
def redondo(R,a,b,pa=1,pb=1):
    n=len(R); o=[]
    for i,(k,u,v) in enumerate(R):
        f=1.0
        if i<a: f=math.sqrt(max(.03,1-((a-i)/a)**2))**pa
        if i>n-b: f=math.sqrt(max(.03,1-((i-(n-b))/b)**2))**pb
        c=(u+v)/2; w=(v-u)/2*f; o.append((k,c-w,c+w))
    return o
cuerpo=redondo([run('c',x,180,1010) for x in range(660,1662)],150,230,.7)
tubo(cuerpo,'c',lambda x,w,t:w*.66*(1-.10*mz(x,1200,1600)),lambda x,y,l:{'cuerpo':1},34,26)
cab=redondo([run('f',y,452,790) for y in range(190,735)],150,30)
tubo(cab,'f',lambda y,w,t:w*(.92-.25*mz(y,520,735)),lambda x,y,l:(lambda k:{'cabeza':1-k,'cuerpo':k})(mz(x,690,760)),24,16)
tr=[run('f',y,452,592) for y in range(640,1205)]
tubo(tr,'f',lambda y,w,t:w*.95,lambda x,y,l:(lambda a,b:{'cabeza':1-a,'trompa':a*(1-b),'punta':a*b})(mz(y,690,800),mz(y,900,1010)),24,8,lados=12)
for l,nm in ((-.47,'i'),(.47,'d')):
    for a,b,y0,y1,pie in ((696,884,820,1305,'del'),(1192,1402,840,1364,'tra')):
        R=[run('f',y,a,b) for y in range(y0,y1)]
        tubo(R,'f',lambda y,w,t:w*.92,lambda x,y,l,p=pie+'_'+nm:(lambda k:{p:1-k,p+'2':k})(mz(y,1090,1170)),26,12,lado=l,piso=y1,lados=14)
def colmillo(l):
    # Curvos y hacia delante, con el color de la foto.
    o=len(V); n=16; P=[]
    for t in np.linspace(0,1,n):
        a=t*3.5; P.append((l*(.26+.30*math.sin(t*2.4)),-1.80-.62*math.sin(a*.85)-.25*t,1.78-.62*math.sin(min(a,3.14)*.95)*.95+.62*t**2.2))
    for t,(x,y,z) in enumerate(P):
        r=.088*(1-(t/(n-1))**1.6*.85); d=np.array(P[min(t+1,n-1)])-np.array(P[max(t-1,0)]); d/=np.linalg.norm(d); a=np.cross(d,(1,0,.01)); a/=np.linalg.norm(a); b=np.cross(d,a)
        for j in range(9):
            g=2*math.pi*j/8; p=np.array((x,y,z))+(a*math.cos(g)+b*math.sin(g))*r; V.append(tuple(p)); U.append(((300+120*t/(n-1)+10*math.cos(g))/2000,1-(815+8*math.sin(g))/1500)); W.append({'cabeza':1})
    for t in range(n-1):
        for j in range(8): a=o+t*9+j; F.append((a,a+1,a+10,a+9))
colmillo(-1); colmillo(1)
bpy.ops.wm.read_factory_settings(use_empty=True)
me=bpy.data.meshes.new('mamut'); me.from_pydata(V,[],F); uv=me.uv_layers.new(name='UV')
for q in me.loops: uv.data[q.index].uv=U[q.vertex_index]
ob=bpy.data.objects.new('mamut',me); bpy.context.collection.objects.link(ob); bpy.context.view_layer.objects.active=ob; ob.select_set(True)
bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.normals_make_consistent(inside=False); bpy.ops.object.mode_set(mode='OBJECT')
nv=np.zeros((len(V),3))
for p in me.polygons:
    for k in p.vertices: nv[k]+=np.array(p.normal)*p.area
g=collections.defaultdict(list)
for k,v in enumerate(V): g[tuple(np.round(v,4))].append(k)
for L in g.values(): nv[L]=nv[L].sum(0)
nv/=np.linalg.norm(nv,axis=1,keepdims=True)+1e-9
for p in me.polygons: p.use_smooth=True
me.normals_split_custom_set_from_vertices([tuple(x) for x in nv])
mat=bpy.data.materials.new('mamut'); mat.use_nodes=True; t=mat.node_tree.nodes.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(D+'sal/mamut.jpg'); b=[x for x in mat.node_tree.nodes if x.type=='BSDF_PRINCIPLED'][0]; mat.node_tree.links.new(t.outputs[0],b.inputs['Base Color']); b.inputs['Roughness'].default_value=.95; me.materials.append(mat)
Y=lambda x:(x-CX)/PX
H={'cuerpo':(0,0,2.0,None),'cabeza':(0,Y(740),2.5,'cuerpo'),'trompa':(0,Y(520),1.95,'cabeza'),'punta':(0,Y(515),1.2,'trompa')}
for l,nm in ((-.47,'i'),(.47,'d')):
    for x,p in ((790,'del'),(1297,'tra')): H[p+'_'+nm]=(l,Y(x),1.35,'cuerpo'); H[p+'_'+nm+'2']=(l,Y(x),.62,p+'_'+nm)
ar=bpy.data.armatures.new('huesos'); ro=bpy.data.objects.new('huesos',ar); bpy.context.collection.objects.link(ro); bpy.context.view_layer.objects.active=ro; bpy.ops.object.mode_set(mode='EDIT')
for h,(x,y,z,p) in H.items():
    e=ar.edit_bones.new(h); e.head=(x,y,z); e.tail=(x,y,z+.2); e.roll=0
    if p: e.parent=ar.edit_bones[p]
bpy.ops.object.mode_set(mode='OBJECT'); gs={h:ob.vertex_groups.new(name=h) for h in H}
for k,w in enumerate(W):
    for h,q in w.items():
        if q>.004: gs[h].add([k],q,'REPLACE')
ob.parent=ro; ob.modifiers.new('h','ARMATURE').object=ro
R=math.radians; S=lambda t,f=0:math.sin(2*math.pi*(t+f)); q=lambda a,e=(1,0,0):Quaternion(e,R(a)); local=lambda Q:Quaternion((Q.w,Q.x,Q.z,-Q.y))
def patas(t,a,b): 
    o={}
    for n,f in (('tra_i',0),('del_i',.25),('tra_d',.5),('del_d',.75)): o[n]=q(-a*S(t,f)); o[n+'2']=q(b*max(0,S(t,f+.27)))
    return o
def quieto(t): return {'cabeza':q(2*S(t)),'trompa':q(-5*S(t,.2)),'punta':q(-9*S(t,.05)),'cuerpo':q(.4*S(t))},0
def camina(t): d=patas(t,17,30); d.update({'cabeza':q(3*S(2*t)),'trompa':q(6*S(t)),'punta':q(10*S(t,.2)),'cuerpo':q(1.2*S(t),(0,1,0))}); return d,.03*S(2*t)
def embiste(t): k=math.sin(min(1,t*1.6)*math.pi); d=patas(t,26*(1-k*.5),30); d.update({'cabeza':q(24*k-10*math.sin(t*6.28)),'trompa':q(-55*k),'punta':q(-50*k),'cuerpo':q(-5*k)}); return d,.05*k
def cae(t): e=min(1,t*1.3)**2; d=patas(0,0,0); d.update({'cuerpo':q(86*e,(0,1,0)),'cabeza':q(14*e),'del_i':q(-24*e),'del_d':q(-14*e),'tra_i':q(20*e),'tra_d':q(12*e)}); return d,-1.05*e
for h in ro.pose.bones: h.rotation_mode='QUATERNION'
bpy.context.scene.render.fps=30; ro.animation_data_create()
for a,(f,n,cic) in {'quieto':(quieto,90,1),'camina':(camina,48,1),'embiste':(embiste,40,1),'cae':(cae,44,0)}.items():
    ac=bpy.data.actions.new(a); ac.use_fake_user=True; ro.animation_data.action=ac
    for k in range(0,n+1,2):
        P,z=f((k/n)%1 if cic else k/n)
        for h in H: pb=ro.pose.bones[h]; pb.rotation_quaternion=local(P.get(h,Quaternion())); pb.keyframe_insert('rotation_quaternion',frame=k)
        pb=ro.pose.bones['cuerpo']; pb.location=(0,z,0); pb.keyframe_insert('location',frame=k)
bpy.ops.export_scene.gltf(filepath=D+'sal/mamut.glb',export_format='GLB',export_animations=True,export_animation_mode='ACTIONS',export_image_format='JPEG',export_jpeg_quality=88,export_force_sampling=False)
print('LISTO mamut',len(V),os.path.getsize(D+'sal/mamut.glb')//1024,'KB')
