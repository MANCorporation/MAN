import socket,json,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); f=s.makefile('rw')
f.readline()
def c(x):
    f.write(json.dumps(x)+'\n'); f.flush()
    while True:
        r=json.loads(f.readline())
        if 'event' not in r: return r
c({'execute':'qmp_capabilities'})
for l in sys.argv[2:]: print(c({'execute':'human-monitor-command','arguments':{'command-line':l}}))
