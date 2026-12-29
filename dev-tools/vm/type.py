# type.py QMP TEXT : types quickly over the monitor's machine protocol, then Return
import json,socket,sys,time
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); f=s.makefile('rw')
def q(**k): f.write(json.dumps(k)+'\n'); f.flush(); f.readline()
f.readline(); q(execute='qmp_capabilities')
P={' ':'spc','-':'minus','/':'slash','.':'dot',';':'semicolon','=':'equal',',':'comma','\n':'ret'}
for c in sys.argv[2]+'\n':
    q(execute='send-key',arguments={'keys':[{'type':'qcode','data':P.get(c,c)}],'hold-time':30}); time.sleep(.06)
