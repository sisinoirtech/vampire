# Arma en Blender el cuerpo, el esqueleto y las animaciones de una persona.
import bpy, json, sys, math, os
import numpy as np
from mathutils import Quaternion, Vector
from scipy.ndimage import gaussian_filter1d as suave
D=os.path.dirname(os.path.abspath(__file__))+'/'; PX=960.0; CX=750; PISO=1858
n=sys.argv[-1]; J=json.load(open(D+f'sal/{n}.json'))
bpy.ops.wm.read_factory_settings(use_empty=True)
X=lambda x:(x-CX)/PX
Z=lambda y:(PISO-y)/PX
V=[];U=[];F=[];W=[]   # puntos, dibujo, caras, pesos
def mezcla(v,a,b): t=max(0,min(1,(v-a)/(b-a))); return t*t*(3-2*t)
def tubo(filas,paso,prof,pesos,eje='y',lados=16,empuje=None,tapa=(1,1),encoge=.985,liso=7):
    f=np.array([r for r in filas if r[2]>r[1]],float); f[:,1]=suave(f[:,1],liso,mode='nearest'); f[:,2]=suave(f[:,2],liso,mode='nearest')
    k=np.unique(np.concatenate([np.arange(0,len(f),paso),[len(f)-1]])); f=f[k]; base=len(V); m=lados+2
    for r in f:
        s,a,b=r; c=(a+b)/2; w=(b-a)/2; d=prof(s,w)
        for lado in (0,1):     # frente y espalda por separado, para que cada uno lleve su dibujo
            for i in range(lados//2+1):
                t=math.pi*i/(lados//2); co=-math.cos(t); se=math.sin(t); p=c+co*w*encoge; pu=c+w*.94*(.42*co+.58*(2*i/(lados//2)-1)); h=se*d*(1 if lado==0 else -1)
                h0=empuje(s,se,lado) if empuje else 0
                if eje=='y': V.append((X(p),-(h/PX)-h0,Z(s))); u,v=pu,s
                else: V.append((X(s),-(h/PX)-h0,Z(p))); u,v=s,pu
                U.append((u/3000+(.5 if lado else 0),1-v/2000)); W.append(pesos(s,X(p) if eje=='y' else X(s)))
    q=lados//2+1
    for i in range(len(f)-1):
        for lado in (0,1):
            for j in range(q-1):
                a=base+i*2*q+lado*q+j; b=a+1; c=a+2*q; d=c+1; F.append((a,b,d,c) if (lado==0)==(eje=='y') else (a,c,d,b))
    for fin,si in ((0,tapa[0]),(len(f)-1,tapa[1])):
        if si:
            o=base+fin*2*q; v=np.mean([V[o+i] for i in range(2*q)],0); V.append(tuple(v)); U.append(tuple(np.mean([U[o+i] for i in range(q)],0))); W.append(W[o]); c=len(V)-1
            for lado in (0,1):
                for j in range(q-1):
                    t=(o+lado*q+j,o+lado*q+j+1,c); F.append(t if ((lado==0)==(eje=='y'))==(fin!=0) else t[::-1])
HOM,COD,MUN=.172,.395,.60; yH=505
# ---- pesos ----
def p_tronco(y,x):
    z=Z(y); q=mezcla(y,905,780); c=mezcla(y,720,600); return {'cadera':1-q,'espalda':q*(1-c),'pecho':q*c}
def p_cabeza(y,x): t=mezcla(y,520,455); return {'pecho':1-t,'cabeza':t}
def p_pierna(s): 
    def f(y,x): a=mezcla(y,1335,1405); b=mezcla(y,1735,1790); return {'muslo_'+s:1-a,'pierna_'+s:a*(1-b),'pie_'+s:a*b}
    return f
def p_falda(y,x):
    t=mezcla(y,930,1180)*.62; s=mezcla(x,-.07,.07); b=p_tronco(y,x); return {**{k:v*(1-t) for k,v in b.items()},'muslo_i':t*(1-s),'muslo_d':t*s}
def p_brazo(s):
    def f(x,_): a=abs(X(x)); h=mezcla(a,HOM-.045,HOM+.045); c=mezcla(a,COD-.03,COD+.03); m=mezcla(a,MUN-.02,MUN+.02); return {'pecho':1-h,'brazo_'+s:h*(1-c),'ante_'+s:h*c*(1-m),'mano_'+s:h*c*m}
    return f
# ---- cuerpo ----
T=J['torso']; hombro=[]
ini=T[0]
for y in range(452,600):   # del cuello a la axila
    t=(y-452)/148; e=math.sin(min(t*1.25,1)*math.pi/2)**.8; c=(ini[1]+ini[2])/2; w=70+(((ini[2]-ini[1])/2)-70)*e; hombro.append((y,c-w,c+w))
ancho_cab=[r for r in J['cabeza']]
def prof_torso(y,w):
    return 62+46*mezcla(y,470,600)-10*mezcla(y,680,820)+34*mezcla(y,860,1100)
tubo([r for r in hombro+T if r[0]<=1258],13,prof_torso,p_falda,tapa=(1,1),liso=26)
LIM=128 if n=='rival' else 112; y0=ancho_cab[0][0]; RT=95 if n=='rival' else 70; cb=[]
for y,a,b_ in ancho_cab:
    if b_<=a: continue
    c=CX; w=max(CX-max(a,CX-LIM),min(b_,CX+LIM)-CX); u=max(0,(y0+RT-y)/RT); w=min(w,(LIM if n=='rival' else 98)*math.sqrt(max(.02,1-u*u))) if u>0 else w
    w=w*(1-.42*mezcla(y,395,474)); cb.append((y,c-w,c+w))
def cabeza(filas,arco,cara,pelo):
    # La cara ocupa el frente; el pelo, un poco más afuera, da la vuelta por detrás.
    f=np.array([r for r in filas if r[2]>r[1]],float); f[:,1]=suave(f[:,1],6,mode='nearest'); f[:,2]=suave(f[:,2],6,mode='nearest'); f=f[np.unique(np.r_[np.arange(0,len(f),8),len(f)-1])]
    for zona,(a0,a1,n,rad) in enumerate(((-arco,arco,10,1.0),(arco-.10,2*math.pi-arco+.10,18,1.075))):
        o=len(V); q=n+1
        for s,a,b in f:
            c=(a+b)/2; w=(b-a)/2
            for i in range(q):
                an=a0+(a1-a0)*i/n; borde=min(1,min(i,n-i)/2.0) if zona else 1; rr=1+(rad-1)*(.25+.75*borde); x=math.sin(an)*w*rr*(.95 if zona==0 else 1); d=math.cos(an)*w*rr*pelo
                if zona==0:
                    k=math.exp(-(an/.16)**2); nariz=.020*k*math.exp(-((s-NARIZ)/17)**2); ceja=.007*math.exp(-(an/.55)**2)*math.exp(-((s-NARIZ+42)/12)**2); barba=.016*math.exp(-(an/.7)**2)*mezcla(s,NARIZ+28,NARIZ+70); ojo=-.006*math.exp(-((abs(an)-.42)/.2)**2)*math.exp(-((s-NARIZ+26)/11)**2); d+=(nariz+ceja+barba+ojo)*PX
                    u=c+w*cara*(an/arco); U.append((u/3000,1-s/2000))
                else:
                    t_=(an-a0)/(a1-a0)*2-1; u=c-w*.93*t_*-1; U.append((u/3000+.5,1-s/2000))
                V.append((X(c)+x/PX,-(d/PX)+.012,Z(s))); W.append(p_cabeza(s,0))
        for i in range(len(f)-1):
            for j in range(n): A=o+i*q+j; F.append((A,A+1,A+q+1,A+q))
    o=len(V); s,a,b=f[0]; V.append((X((a+b)/2),.01,Z(s)+.012)); U.append(((a+b)/2/3000+.5,1-(s+14)/2000)); W.append(p_cabeza(s,0))
    base=o-(18+1)*len(f)
    for j in range(18): F.append((base+j+1,base+j,o))
NARIZ=dict(obrero=352,guerrera=345,rival=362)[n]
if n=='rival': cabeza(cb,1.02,.70,1.02)
else: cabeza(cb,1.12,.86,1.10)
for s in 'id':
    r=[(y,a,b) for y,a,b in J['pierna_'+s] if b>a]; r=[q for q in r if q[0]>=1215]
    def pie(y,se,l): t=mezcla(y,1735,1835); return (.125*se*t if l==0 else .0) + .012*t
    tubo(r,14,lambda y,w:min(w,66)*(1.0+.08*mezcla(y,1400,1500)),p_pierna(s),empuje=pie)
    c=J['brazo_'+s]; c=c if s=='i' else c[::-1]; c=[(x,a,b) for x,a,b in c if b>a]
    c=[(x,a if abs(X(x))>.2 else max(a,455),min(b,a+118)) for x,a,b in c]
    tubo(c,12,lambda x,w:w*(1-.45*mezcla(abs(X(x)),.60,.66)),p_brazo(s),eje='x',lados=12,tapa=(1,1))
me=bpy.data.meshes.new(n); me.from_pydata(V,[],F); uv=me.uv_layers.new(name='UV')
for l in me.loops: uv.data[l.index].uv=U[l.vertex_index]
ob=bpy.data.objects.new(n,me); bpy.context.collection.objects.link(ob)
bpy.context.view_layer.objects.active=ob; ob.select_set(True); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.normals_make_consistent(inside=False); bpy.ops.object.mode_set(mode='OBJECT')
# Normales suaves también en la costura entre frente y espalda.
import collections
nv=np.zeros((len(V),3)); 
for p in me.polygons:
    for i in p.vertices: nv[i]+=np.array(p.normal)*p.area
g=collections.defaultdict(list)
for i,v in enumerate(V): g[tuple(np.round(v,4))].append(i)
for L in g.values():
    s=nv[L].sum(0); nv[L]=s
nv/=np.linalg.norm(nv,axis=1,keepdims=True)+1e-9
for p in me.polygons: p.use_smooth=True
me.normals_split_custom_set_from_vertices([tuple(x) for x in nv])
mat=bpy.data.materials.new(n); mat.use_nodes=True; t=mat.node_tree.nodes.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(D+f'sal/{n}.jpg'); b=mat.node_tree.nodes['Principled BSDF'] if 'Principled BSDF' in mat.node_tree.nodes else [x for x in mat.node_tree.nodes if x.type=='BSDF_PRINCIPLED'][0]
mat.node_tree.links.new(t.outputs[0],b.inputs['Base Color']); b.inputs['Roughness'].default_value=.85; me.materials.append(mat)
# ---- esqueleto: todos los huesos miran hacia arriba, así girar es fácil de pensar ----
H={'cadera':(0,0,.97,None),'espalda':(0,0,1.08,'cadera'),'pecho':(0,0,1.24,'espalda'),'cabeza':(0,.01,1.44,'pecho')}
for s,k in (('i',-1),('d',1)):
    H['brazo_'+s]=(k*HOM,0,Z(yH),'pecho'); H['ante_'+s]=(k*COD,0,Z(yH+18),'brazo_'+s); H['mano_'+s]=(k*MUN,0,Z(yH+30),'ante_'+s)
    H['muslo_'+s]=(k*.092,0,.93,'cadera'); H['pierna_'+s]=(k*.107,0,Z(1370),'muslo_'+s); H['pie_'+s]=(k*.122,0,Z(1762),'pierna_'+s)
ar=bpy.data.armatures.new('huesos'); ro=bpy.data.objects.new('huesos',ar); bpy.context.collection.objects.link(ro); bpy.context.view_layer.objects.active=ro; bpy.ops.object.mode_set(mode='EDIT')
for h,(x,y,z,p) in H.items():
    e=ar.edit_bones.new(h); e.head=(x,y,z); e.tail=(x,y,z+.1); e.roll=0
    if p: e.parent=ar.edit_bones[p]
bpy.ops.object.mode_set(mode='OBJECT')
gs={h:ob.vertex_groups.new(name=h) for h in H}
for i,w in enumerate(W):
    for h,k in w.items():
        if k>.004: gs[h].add([i],k,'REPLACE')
ob.parent=ro; mo=ob.modifiers.new('h','ARMATURE'); mo.object=ro
# ---- animaciones ----
R=math.radians
def q(x=0,y=0,z=0): # giros en ejes del mundo: x hacia delante y atrás, y de lado, z alrededor
    e=Quaternion((1,0,0),R(x)); f=Quaternion((0,1,0),R(y)); g=Quaternion((0,0,1),R(z)); return e,f,g
def local(Q): return Quaternion((Q.w,Q.x,Q.z,-Q.y))
def brazo(s,ad,abre,codo,tuerce=0):
    # ad: cuánto sube hacia delante; abre: separado del cuerpo; codo: cuánto se dobla
    k=-1 if s=='i' else 1
    Q=Quaternion((1,0,0),R(-ad))@Quaternion((0,1,0),R(k*(80-abre)))@Quaternion((1,0,0),R(tuerce)); C=Quaternion((0,0,1),R(-k*codo)); return {'brazo_'+s:Q,'ante_'+s:C}
def pierna(s,ad,dobla,abre=0):
    k=-1 if s=='i' else 1
    return {'muslo_'+s:Quaternion((1,0,0),R(-ad))@Quaternion((0,1,0),R(-k*abre)),'pierna_'+s:Quaternion((1,0,0),R(dobla)),'pie_'+s:Quaternion((1,0,0),R(ad*.55-dobla*.55))}
def tronco(inc=0,gira=0,lado=0,cab=0):
    return {'cadera':Quaternion((1,0,0),R(inc*.35)),'espalda':Quaternion((1,0,0),R(inc*.35))@Quaternion((0,0,1),R(gira*.5)),'pecho':Quaternion((1,0,0),R(inc*.3))@Quaternion((0,0,1),R(gira*.5))@Quaternion((0,1,0),R(lado)),'cabeza':Quaternion((1,0,0),R(-inc*.75+cab))@Quaternion((0,0,1),R(-gira*.7))}
S=lambda t,f=0:math.sin(2*math.pi*(t+f))
def ciclo(v,t):
    m=len(v); u=(t%1)*m; i=int(u); f=u-i; a,b,c,d=[v[(i+k)%m] for k in (-1,0,1,2)]; return b+.5*f*(c-a+f*(2*a-5*b+4*c-d+f*(3*(b-c)+d-a)))
MU=[24,14,0,-14,-20,-6,16,28]; RO=[4,12,8,6,26,52,44,12]
MC=[38,20,-4,-26,-30,4,38,50]; RC=[14,30,20,12,52,96,84,32]
def une(*d):
    o={}
    for x in d:o.update(x)
    return o
def quieto(t): # respira, cambia el peso de un pie al otro y mira alrededor
    p=S(t*.5); return une(tronco(2+1.2*S(t),3*S(t*.5,.1),1.6*p,1.5*S(t,.2)),{'cabeza':Quaternion((0,0,1),R(16*S(t*.5,.3)))},brazo('i',3+2*S(t),9,16+3*S(t)),brazo('d',4+2*S(t,.1),9,22+3*S(t)),pierna('i',5+2*p,7+3*max(0,p),4),pierna('d',-4+2*p,7+3*max(0,-p),4)),-.012-.006*S(t)
def camina(t): # el talón adelante, el cuerpo sube al pasar y los brazos van al revés
    return une(tronco(6+1.5*S(2*t),-11*S(t,.06),2.5*S(t,.0),-1),brazo('i',30*S(t,.53)+4,9,26+14*S(t,.58)),brazo('d',30*S(t,.03)+4,9,26+14*S(t,.08)),pierna('i',ciclo([27,17,2,-14,-23,-10,17,31],t+.5),ciclo([5,15,10,7,30,60,54,16],t+.5)),pierna('d',ciclo([27,17,2,-14,-23,-10,17,31],t),ciclo([5,15,10,7,30,60,54,16],t))),-.028+.022*S(2*t,.55)
def corre(t): return une(tronco(20+2*S(2*t),-16*S(t,.06),2*S(t),-2),brazo('i',54*S(t,.53)+6,10,88+14*S(t,.53)),brazo('d',54*S(t,.03)+6,10,88+14*S(t,.03)),pierna('i',ciclo(MC,t+.5),ciclo(RC,t+.5)),pierna('d',ciclo(MC,t),ciclo(RC,t))),-.03+.045*S(2*t,.62)
TM=[44,34,18,0,-20,-34,-8,30]; TR=[34,40,32,20,10,16,62,58]
def tira(t): # la cuerda al hombro: una mano en el pecho, la otra estirada atrás, y empuja con las piernas
    e=S(2*t,.1); g=10*S(t,.06); return une(tronco(36+5*e,g,0,16),brazo('d',44+5*e,4,128,0),brazo('i',20+6*e-g*.5,5,112,0),pierna('i',ciclo(TM,t+.5),ciclo(TR,t+.5)),pierna('d',ciclo(TM,t),ciclo(TR,t))),-.115+.022*e
def carga(t): a,z=camina(t); a=dict(a); a.update(brazo('i',150+3*S(2*t),16,62)); a.update(brazo('d',150+3*S(2*t),16,62)); a.update(tronco(5+1.5*S(2*t),-4*S(t,.06),2*S(t),2)); return a,z-.012
def golpe(t): # toma vuelo lento por sobre el hombro, cae rápido, y el golpe lo frena
    k=ciclo([.05,.3,.62,.9,1.0,.98,.25,-.28,-.3,-.2,-.1,-.02],t); return une(tronco(26-38*k,26*k-8,-5*k,-6),brazo('d',46+118*k,8+6*max(k,0),20+82*max(k,0)),brazo('i',52+86*max(k,-.1),-14,46+50*max(k,0)),pierna('i',26-13*k,32-20*k,5),pierna('d',-20+9*k,24-12*k,6)),-.085+.065*k
def lanza(t): # recoge, entra con el pie y estoca
    k=ciclo([-.1,-.5,-.9,-1,-.6,1.0,1.15,.9,.45,.15],t); m=max(k,0); return une(tronco(14+15*m,-34*k,0,-4),brazo('d',30+52*m-24*max(-k,0),16,104-92*m),brazo('i',58+14*m,4,62-34*m),pierna('i',20+26*m,26+20*m,5),pierna('d',-16-20*m,22-10*m,6)),-.05-.085*m
def cae(t): # se dobla, las rodillas ceden y cae de espaldas
    a=min(1,t*2.4); e=max(0,min(1,(t-.16)*1.75)); e=e*e*(3-2*e); rebote=.02*math.sin(max(0,min(1,(t-.73)*4))*math.pi)
    r=dict(tronco(22*math.sin(a*math.pi*.9)*(1-e),0,10*e,-24*e+20*a*(1-e))); r.update(brazo('i',40*a*(1-e)-10*e,14+52*e,60*(1-e)+12)); r.update(brazo('d',54*a*(1-e)+34*e,14+44*e,70*(1-e)+34*e)); r.update(pierna('i',42*a*(1-e)+34*e,70*a*(1-e)+58*e,4+8*e)); r.update(pierna('d',24*a*(1-e)-4*e,52*a*(1-e)+14*e,4+10*e)); r['cadera']=Quaternion((1,0,0),R(-86*e)); return r,-.16*a*(1-e)-.80*e+rebote
def vitorea(t): k=.5+.5*S(t); return une(tronco(-7+5*k,8*S(t*.5)),brazo('i',158+14*k,14,16+46*k),brazo('d',158+14*(1-k),14,16+46*(1-k)),pierna('i',6+8*k,12+18*k,6),pierna('d',4+8*k,12+18*k,6)),-.05+.07*(1-k)
AN={'quieto':(quieto,120,2),'camina':(camina,32,1),'corre':(corre,22,1),'tira':(tira,44,1),'carga':(carga,32,1),'golpea':(golpe,34,1),'lanza':(lanza,28,1),'cae':(cae,38,0),'vitorea':(vitorea,52,2)}
for b_ in ro.pose.bones: b_.rotation_mode='QUATERNION'
bpy.context.scene.render.fps=30; ro.animation_data_create()
for a,(f,c,vuelve) in AN.items():
    ac=bpy.data.actions.new(a); ac.use_fake_user=True; ro.animation_data.action=ac; prev={}
    for k in range(0,c+1,2):
        P,z=f((k/c)*vuelve if vuelve else k/c)
        for h in H:
            w=local(P.get(h,Quaternion()));
            if h in prev and prev[h].dot(w)<0: w=-w
            prev[h]=w; pb=ro.pose.bones[h]; pb.rotation_quaternion=w; pb.keyframe_insert('rotation_quaternion',frame=k)
        pb=ro.pose.bones['cadera']; pb.location=(0,z,0); pb.keyframe_insert('location',frame=k)
ro.animation_data.action=bpy.data.actions['quieto']
bpy.ops.export_scene.gltf(filepath=D+f'sal/{n}.glb',export_format='GLB',export_animations=True,export_animation_mode='ACTIONS',export_image_format='JPEG',export_jpeg_quality=88,export_yup=True,export_force_sampling=False)
print('LISTO',n,len(V),len(F),os.path.getsize(D+f'sal/{n}.glb')//1024,'KB',[a.name for a in bpy.data.actions])
