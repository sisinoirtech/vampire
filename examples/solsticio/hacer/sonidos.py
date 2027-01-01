import numpy as np, subprocess, wave, os
R=44100; D='../sonidos/'; rng=np.random.default_rng(7)
from scipy.signal import butter,sosfilt
t=lambda s:np.arange(int(R*s))/R
def filt(x,f,k='low',o=2): return sosfilt(butter(o,np.array(f)/(R/2),k,output='sos'),x)
def ruido(s): return rng.standard_normal(int(R*s))
def env(s,a,d): x=t(s); return np.clip(x/a,0,1)*np.exp(-np.maximum(x-a,0)/d)
def barrido(s,f0,f1): x=t(s); return np.sin(2*np.pi*np.cumsum(f0*(f1/f0)**(x/s))/R)
def soplo(s,f0,f1,a,d,q=.5):
    # ruido por un filtro que se mueve
    n=ruido(s); out=np.zeros_like(n); lo=bp=0; x=t(s); f=f0*(f1/f0)**(x/s); g=2*np.sin(np.pi*np.minimum(f,9000)/R)
    for i in range(len(n)):
        lo+=g[i]*bp; hi=n[i]-lo-q*bp; bp+=g[i]*hi; out[i]=bp
    return out*env(s,a,d)
def sala(x,mez=.25,s=.9):
    ir=ruido(s)*np.exp(-t(s)/(s/5)); ir=filt(ir,3500); ir/=np.sqrt((ir**2).sum()); y=np.concatenate([x,np.zeros(len(ir))]); w=np.fft.irfft(np.fft.rfft(y,2*len(y))*np.fft.rfft(ir,2*len(y)))[:len(y)]
    return y+w*mez
def g(n,x,v=.8):
    x=x/np.abs(x).max()*v; k=int(R*.02); x[-k:]*=np.linspace(1,0,k)
    # corta la cola muda
    m=np.nonzero(np.abs(x)>.002)[0]; x=x[:m[-1]+1]
    w=wave.open('/tmp/x_%s.wav'%n,'wb'); w.setparams((1,2,R,0,'NONE','')); w.writeframes((x*32767).astype('<i2').tobytes()); w.close()
    subprocess.run(['ffmpeg','-v','error','-y','-i','/tmp/x_%s.wav'%n,'-c:a','libvorbis','-q:a','4',D+n+'.ogg'],check=True); os.remove('/tmp/x_%s.wav'%n)
def nota(f,s,arm=(1,.5,.25,.12),d=.4): x=t(s); return sum(a*np.sin(2*np.pi*f*(i+1)*x*(1+.0004*i*i))*np.exp(-x*(1+i*.8)/d) for i,a in enumerate(arm))*np.clip(x/.004,0,1)
def junta(*p):
    n=max(int(R*o)+len(x) for o,x in p); y=np.zeros(n)
    for o,x in p: y[int(R*o):int(R*o)+len(x)]+=x
    return y
for i in range(3): g(f'paso{i+1}',filt(ruido(.12),[180,900+250*i],'band')*env(.12,.004,.022)+.5*filt(ruido(.12),[2500,6000],'band')*env(.12,.002,.02)*.5,.35)
g('salto',soplo(.28,500,1500,.03,.07)+.5*barrido(.28,150,260)*env(.28,.01,.06),.5)
g('doble',junta((0,soplo(.4,700,2600,.04,.1)),(.07,.6*soplo(.3,1500,600,.03,.08)),(0,.3*nota(740,.4,d=.12))),.55)
g('cae',filt(ruido(.3),220)*env(.3,.003,.05)*3+.35*filt(ruido(.3),[600,2500],'band')*env(.3,.004,.05),.6)
g('embiste',sala(soplo(.45,400,3800,.02,.11,.35)+.8*barrido(.45,170,55)*env(.45,.005,.12),.15),.8)
for i in range(2): g(f'ala{i+1}',filt(ruido(.22),[150,700+200*i],'band')*env(.22,.05,.045),.5)
g('murcielago',sala(junta((0,soplo(.4,2200,500,.03,.1)),(.05,.25*barrido(.12,5200,7400)*env(.12,.01,.03)),(.16,.2*barrido(.1,6000,8200)*env(.1,.01,.03))),.2),.55)
g('gota',sala(nota(1318.5,.8,(1,.35,.18,.1),.16)+junta((.06,.8*nota(1975.5,.8,(1,.3,.12),.18)))[:int(R*.8)],.3),.5)
g('rebota',sala(barrido(.5,130,520)*env(.5,.005,.13)*(1+.4*np.sin(2*np.pi*26*t(.5)))+.4*filt(ruido(.5),500)*env(.5,.003,.04),.15),.7)
g('farol',sala(junta((0,.7*soplo(.6,300,1800,.08,.18)),*[(.08+i*.07,.5*nota(f,1.6,d=.5)) for i,f in enumerate([440,554.4,659.3,880])]),.4,1.4),.7)
g('quiebra',junta(*[(i*.035+rng.random()*.02,filt(ruido(.12),[300+400*rng.random(),2500+2000*rng.random()],'band')*env(.12,.001,.018)*(1-.08*i)) for i in range(9)]),.6)
g('vence',sala(soplo(.7,2600,180,.01,.2,.3)+.5*barrido(.7,420,60)*env(.7,.01,.2)*(1+.6*np.sin(2*np.pi*38*t(.7))),.35),.8)
g('muere',sala(junta((0,barrido(1.1,330,48)*env(1.1,.01,.35)),(0,.7*soplo(1.1,4000,300,.01,.35,.4)),(0,.5*nota(110,1.1,d=.5)),(0,.5*nota(116.5,1.1,d=.5))),.4,1.4),.85)
q=filt(ruido(2.2),[1800,7000],'band'); q*=.45+np.clip(filt(ruido(2.2),18)*6,0,1.5); k=int(R*.2); q[:k]=q[:k]*np.linspace(0,1,k)+q[-k:]*np.linspace(1,0,k); q=q[:-k]; 
g('quema',np.concatenate([q,np.zeros(1)]),.5)
g('amanece',sala(junta(*[(i*.12,np.clip(t(3)/1.2,0,1)*np.exp(-np.maximum(t(3)-1.6,0)/.5)*sum(np.sin(2*np.pi*f*d*t(3)) for d in (1,1.004,.996,2.001))) for i,f in enumerate([146.8,220,293.7,440])]),.5,1.6),.8)
g('gana',sala(junta(*[(i*.13,nota(f,1.8,d=.55)) for i,f in enumerate([293.7,370,440,587.3,740,880])]),.45,1.6),.7)
g('puerta',sala(filt(ruido(1.2),[60,400],'band')*env(1.2,.2,.35)*(1+.7*np.sin(2*np.pi*17*t(1.2)))*2+junta((.95,1.5*barrido(.25,90,45)*env(.25,.004,.08)))[:int(R*1.2)],.3),.7)
M=os.path.dirname(__file__)+'/musica/'
def madera(s=.2,f=300): return filt(ruido(s),[f,f*4],'band')*env(s,.001,.018)+.6*nota(f*.9,s,(1,.6,.3),.03)
for i in range(3): g(f'hacha{i+1}',sala(junta((0,madera(.22,260+60*i)),(.012,.5*filt(ruido(.1),[2000,6000],'band')*env(.1,.001,.012))),.2,.6),.5)
g('clic',madera(.08,700),.3); g('orden',junta((0,madera(.1,420)),(.07,madera(.1,560))),.4)
for i in range(2): g(f'golpe{i+1}',sala(junta((0,soplo(.16,900,3200,.03,.05)),(.07,filt(ruido(.2),[90,500+150*i],'band')*env(.2,.002,.035)*2.4)),.15),.6)
g('entrega',junta((0,madera(.12,340)),(.05,.5*nota(587,.5,d=.12)),(.12,.5*nota(880,.5,d=.14))),.4)
g('cae',sala(filt(ruido(.4),260)*env(.4,.004,.07)*3+.4*barrido(.4,190,80)*env(.4,.01,.08),.3),.6)
g('nace',sala(junta((0,nota(392,.7,d=.2)),(.1,nota(523,.8,d=.25))),.3),.4)
g('construido',sala(junta(*[(i*.11,madera(.14,300+70*i)) for i in range(4)],(.5,.7*nota(440,1,d=.3)),(.6,.7*nota(660,1,d=.35))),.3),.6)
r=filt(ruido(3.2),[35,190],'band'); r*=.6+.4*np.sin(2*np.pi*3.1*t(3.2))+.5*np.clip(filt(ruido(3.2),9)*9,-.4,1.2); k=int(R*.25); r[:k]=r[:k]*np.linspace(0,1,k)+r[-k:]*np.linspace(1,0,k); g('rueda',np.r_[r[:-k],[0]],.6)
g('puesta',sala(junta((0,2.2*barrido(1,80,32)*env(1,.003,.28)),(0,1.6*filt(ruido(1),300)*env(1,.002,.12)),(.05,.5*filt(ruido(.8),[800,3000],'band')*env(.8,.004,.1)),*[(.35+i*.1,.45*nota(f,1.6,d=.5)) for i,f in enumerate([196,294,392,587])]),.4,1.6),.9)
def cuerno(f,s): x=t(s); return sum(np.sin(2*np.pi*f*n*x*(1+.004*np.sin(2*np.pi*5*x)))/n**1.1*np.clip(x/.12,0,1)*np.exp(-np.maximum(x-s*.7,0)/.1) for n in range(1,9))
g('ataque',sala(junta((0,cuerno(110,.9)),(.8,cuerno(146.8,1.3))),.5,1.6),.75)
g('gana',sala(junta((0,cuerno(146.8,1)),(.8,cuerno(220,1)),(1.6,cuerno(293.7,2.4)),(1.6,.8*cuerno(220,2.4)),(1.6,.8*cuerno(369.9,2.4))),.5,2),.8)
g('pierde',sala(junta((0,cuerno(146.8,1.1)),(1,cuerno(130.8,1.1)),(2,cuerno(98,2.4))),.5,2),.75)
g('mamut',sala(junta((0,sum(np.sin(2*np.pi*np.cumsum((210+260*np.sin(np.pi*t(1.2)/1.2)**.7)*n*(1+.02*np.sin(2*np.pi*31*t(1.2))))/R)/n for n in range(1,10))*env(1.2,.08,.5))),.4),.7)
