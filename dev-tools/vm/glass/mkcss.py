import re,sys
s=open(sys.argv[1]).read()
def const(n):
    m=re.search(r"const %s = '([^']*)';"%n,s); return m.group(1)
def tmpl(n):
    a=s.index('const %s = `'%n)+len('const %s = `'%n); b=s.index('`;',a); return s[a:b]
mark=const('SEE_THROUGH_MARK')
block=const('CSS_BEGIN')+tmpl('CONTROLS_CSS')+tmpl('SEE_THROUGH_CSS').replace('${SEE_THROUGH_MARK}',mark)+const('CSS_END')+'\n'
p=sys.argv[2]; t=open(p).read()
a=t.find(const('CSS_BEGIN')); b=t.find(const('CSS_END'))
t=(t[:a]+block+t[b+len(const('CSS_END'))+1:]) if a>=0 else t+block
open(p,'w').write(t); print('written',len(block))
