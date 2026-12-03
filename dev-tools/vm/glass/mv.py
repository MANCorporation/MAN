# clk.py X Y: real click at screen pixel (screen size W x H from the environment, default 1920x1056; Q = QMP socket)
import json,socket,sys,time,os
s=socket.socket(socket.AF_UNIX); s.connect(os.environ['Q']); f=s.makefile('rw'); f.readline()
def cmd(c,a=None):
    f.write(json.dumps({"execute":c,**({"arguments":a} if a else {})})+"\n"); f.flush()
    while True:
        r=json.loads(f.readline())
        if 'return' in r or 'error' in r: return r
cmd("qmp_capabilities")
W,H=int(os.environ.get("W",1920)),int(os.environ.get("H",1056))
def mv(x,y): cmd("input-send-event",{"events":[{"type":"abs","data":{"axis":"x","value":int(x*32767/W)}},{"type":"abs","data":{"axis":"y","value":int(y*32767/H)}}]})
pts=[int(v) for v in sys.argv[1:]]
for i in range(0,len(pts),2):
    mv(pts[i],pts[i+1]); time.sleep(0.12)
