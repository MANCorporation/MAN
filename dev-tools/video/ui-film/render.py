#!/usr/bin/env python3
"""rnd.py URL OUT FPS N T0 T1 [k/n]: draws the film's frames with headless Firefox (Marionette).
Every frame is render(t) of the page (SIZE x SCALE), PNG; existing frames are kept (resume)."""
import shutil,socket,json,sys,os,time,subprocess,base64,tempfile,concurrent.futures as C
url,out,fps,n=sys.argv[1],sys.argv[2],float(sys.argv[3]),int(sys.argv[4]); t0,t1=float(sys.argv[5]),float(sys.argv[6])
PW,PH=(int(x) for x in os.environ.get('SIZE','1920x1080').split('x')); scale=float(os.environ.get('SCALE','2')); os.makedirs(out,exist_ok=True)
step=1/fps; frames=[i for i in range(round(t0*fps),round(t1*fps)) if not os.path.exists(f'{out}/{i:05d}.png')]
if os.environ.get('FRAMES'): frames=sorted({int(x) for x in os.environ['FRAMES'].split(',')})
class M:
    def __init__(s,port):
        for _ in range(200):
            try: s.s=socket.create_connection(('127.0.0.1',port)); break
            except OSError: time.sleep(.15)
        s.b=b''; s.i=0; s.rd()
    def rd(s):
        while b':' not in s.b: s.b+=s.s.recv(1<<20)
        k,s.b=s.b.split(b':',1); k=int(k); parts=[s.b]; g=len(s.b)
        while g<k:
            d=s.s.recv(1<<20); parts.append(d); g+=len(d)
        a=b''.join(parts); s.b=a[k:]; return json.loads(a[:k])
    def c(s,name,p={}):
        s.i+=1; m=json.dumps([0,s.i,name,p]).encode(); s.s.sendall(str(len(m)).encode()+b':'+m)
        r=s.rd()
        if r[2]: raise SystemExit(f'{name}: {r[2]}')
        return r[3]
def work(w):
    mine=frames[w::n]
    if not mine: return 0
    d=tempfile.mkdtemp(prefix='ff'); port=29100+os.getpid()%500*20+w
    open(d+'/user.js','w').write(''.join(f'user_pref("{k}",{json.dumps(v)});\n' for k,v in {'marionette.port':port,'layout.css.devPixelsPerPx':str(scale),'toolkit.telemetry.enabled':False,'browser.shell.checkDefaultBrowser':False,'datareporting.policy.dataSubmissionEnabled':False,'gfx.webrender.software':True,'layout.css.getBoxQuads.enabled':True,'ui.prefersReducedMotion':0,'app.update.enabled':False,'network.captive-portal-service.enabled':False,'network.connectivity-service.enabled':False,'security.fileuri.strict_origin_policy':False}.items()))
    p=subprocess.Popen(['firefox','--headless','--marionette','--no-remote','--profile',d,'--window-size=1920,1080'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,env={**os.environ,'MOZ_HEADLESS_WIDTH':str(PW+300),'MOZ_HEADLESS_HEIGHT':str(PH+300)},start_new_session=True)
    try:
        m=M(port); m.c('WebDriver:NewSession',{'capabilities':{'alwaysMatch':{'acceptInsecureCerts':True}}})
        m.c('WebDriver:SetWindowRect',{'width':PW,'height':PH+200}); m.c('WebDriver:Navigate',{'url':url})
        for _ in range(60):   # until the page has exactly the size asked for
            iw,ih,ow,oh=m.c('WebDriver:ExecuteScript',{'script':'return [innerWidth,innerHeight,outerWidth,outerHeight]','args':[]})['value']
            if (iw,ih)==(PW,PH): break
            m.c('WebDriver:SetWindowRect',{'width':max(500,ow+PW-iw),'height':max(600,oh+PH-ih)}); time.sleep(.4)
        else: raise SystemExit('window size')
        miss=m.c('WebDriver:ExecuteAsyncScript',{'script':'const d=arguments[0]; ready().then(()=>d(window.bad||[]),e=>d([String(e)]))','args':[]})['value']
        if miss and w==0: print('missing:',miss)
        for i in mine:
            m.c('WebDriver:ExecuteAsyncScript',{'script':'const d=arguments[1]; render(arguments[0]); requestAnimationFrame(()=>requestAnimationFrame(()=>d(1)))','args':[i*step]})
            b=base64.b64decode(m.c('WebDriver:TakeScreenshot',{'full':False,'hash':False})['value'])
            if (int.from_bytes(b[16:20],'big'),int.from_bytes(b[20:24],'big'))!=(round(PW*scale),round(PH*scale)): raise SystemExit(f'frame {i}: wrong size')
            open(f'{out}/{i:05d}.tmp','wb').write(b); os.rename(f'{out}/{i:05d}.tmp',f'{out}/{i:05d}.png')
    finally:
        os.killpg(p.pid,15); p.wait(); shutil.rmtree(d,ignore_errors=True)
    return len(mine)
a=time.time()
with C.ThreadPoolExecutor(n) as e: k=sum(e.map(work,range(n)))
print(f'{k} frames in {time.time()-a:.1f} s')
