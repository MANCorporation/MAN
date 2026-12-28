#!/usr/bin/env python3
"""still.py OUT.png COLS SCALE BAR[:SIXTEENTH]...: a sheet of stills of the film, to look at while editing."""
import subprocess,sys,os,tempfile,shutil
d=os.path.dirname(os.path.abspath(__file__)); out,cols,scale=sys.argv[1:4]; tm=tempfile.mkdtemp(prefix='st'); s16=60/140/4
fs=[]
for a in sys.argv[4:]:
    b,_,s=a.partition(':'); fs.append(round(((float(b)*16)+float(s or 0))*s16*60)-round(float(os.environ.get('BAR0','0'))*16*s16*60))
env={**os.environ,'SCALE':scale,'FRAMES':','.join(map(str,fs))}
subprocess.run([sys.executable,d+'/render.py','file://'+d+'/'+os.environ.get('PAGE','film.html'),tm,'60','6','0','0'],env=env,check=True)
subprocess.run(['ffmpeg','-v','error','-y']+sum((['-i',f'{tm}/{f:05d}.png'] for f in fs),[])+['-filter_complex',''.join(f'[{i}]' for i in range(len(fs)))+f'concat=n={len(fs)}:v=1,tile={cols}x{-(-len(fs)//int(cols))}:padding=6:color=red','-frames:v','1',out],check=True); shutil.rmtree(tm)
