# dragk.py x1 y1 x2 y2 [esc] [shot]: slow real drag; esc before release
import json,socket,sys,time,os,subprocess
s=socket.socket(socket.AF_UNIX); s.connect('bf.qmp'); f=s.makefile('rw'); f.readline()
def cmd(c,a=None):
    f.write(json.dumps({"execute":c,**({"arguments":a} if a else {})})+"\n"); f.flush()
    while True:
        r=json.loads(f.readline())
        if 'return' in r or 'error' in r: return r
cmd("qmp_capabilities")
def mv(x,y): cmd("input-send-event",{"events":[{"type":"abs","data":{"axis":"x","value":int(x*32767/1920)}},{"type":"abs","data":{"axis":"y","value":int(y*32767/1080)}}]})
def btn(d): cmd("input-send-event",{"events":[{"type":"btn","data":{"down":d,"button":"left"}}]})
a,b,c,d=map(int,sys.argv[1:5]); mv(a-4,b); time.sleep(.2); mv(a,b); time.sleep(.25); btn(True); time.sleep(.15)
for i in range(1,26): mv(a+(c-a)*i/25,b+(d-b)*i/25); time.sleep(.025)
time.sleep(.3)
if 'mid' in sys.argv: subprocess.run(['python3','-I','shot.py','bf.mon',sys.argv[-1]])
if 'esc' in sys.argv:
    for down in (True,False): cmd("input-send-event",{"events":[{"type":"key","data":{"down":down,"key":{"type":"qcode","data":"esc"}}}]})
    time.sleep(.3)
btn(False); time.sleep(.6)
