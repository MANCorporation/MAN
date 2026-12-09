# mv1.py X Y: move the pointer (no click); W, H, Q as for clk.py
import json,socket,os,sys
s=socket.socket(socket.AF_UNIX); s.connect(os.environ['Q']); f=s.makefile('rw'); f.readline()
def c(x,a=None):
    f.write(json.dumps({'execute':x,**({'arguments':a} if a else {})})+'\n'); f.flush(); f.readline()
W,H=int(os.environ.get('W',1920)),int(os.environ.get('H',1056)); x,y=int(sys.argv[1]),int(sys.argv[2])
c('qmp_capabilities'); c('input-send-event',{'events':[{'type':'abs','data':{'axis':'x','value':int(x*32767/W)}},{'type':'abs','data':{'axis':'y','value':int(y*32767/H)}}]})
