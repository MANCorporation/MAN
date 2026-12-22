# drag widgets by their middle, compare the saved layout before and after
import subprocess,re,os,json,sys,ast
S='/tmp/claude-1000/s/223133919096/scratchpad'
def lay():
    o=subprocess.run(['bash',S+'/vm.sh','lay.sh'],capture_output=True,text=True).stdout.strip()
    o=o[o.index("'")+1:o.rindex("'")] if o.startswith("'") else o
    try: l=json.loads(o)
    except Exception: l=ast.literal_eval(o)
    return {i['id']:(i['place'],i.get('x'),i.get('y')) for i in l}
T=json.loads(sys.argv[1]); a=lay()
for id,x,y,X,Y in T:
    subprocess.run(['python3','-I',S+'/dragk.py',*map(str,(x,y,X,Y))]); b=lay()
    ch=[k for k in b if a.get(k)!=b[k]]
    print(id,'OK' if ch==[id] else 'WRONG',ch,a.get(id),b.get(id),flush=True); a=b
