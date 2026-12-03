import socket,sys,time
# supers.py MON N GAP: press Super N times, GAP seconds apart
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.settimeout(2)
n=int(sys.argv[2]); gap=float(sys.argv[3])
for i in range(n):
    s.sendall(b'sendkey meta_l 60\n'); time.sleep(gap)
time.sleep(0.3)
