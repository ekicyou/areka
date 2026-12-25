import re,glob,os,sys,itertools
tracked=set(os.popen('git ls-files').read().split('\n'))
base={}
for t in tracked: base.setdefault(t.rsplit('/',1)[-1],[]).append(t)
def brace(p):
    m=re.search(r'\{([^{}]*)\}',p)
    if not m: return [p]
    return [y for x in m[1].split(',') for y in brace(p[:m.start()]+x.strip()+p[m.end():])]
def foot(s):
    d=f'.kiro/specs/{s}/'
    out=set()
    for f in ('design.md','tasks.md'):
        if not os.path.exists(d+f): continue
        t=open(d+f,encoding='utf8').read()
        for q in re.findall(r'`([^`\n]+)`',t):
            for p in brace(q):
                p=re.sub(r':\d.*','',p)
                if re.fullmatch(r'[\w./-]+\.(rs|toml|ps1|yml|txt|lock)',p):
                    if p in tracked: out.add(p)
                    elif '/' in p:
                        c=[t for t in base.get(p.rsplit('/',1)[-1],[]) if t.endswith('/'+p)]
                        if len(c)==1: out.add(c[0])
    return out
S=sys.argv[1:]
F={s:foot(s) for s in S}
for s in S: print(s,len(F[s]))
for a,b in itertools.combinations(S,2):
    i=sorted(F[a]&F[b])
    if i: print(a,'x',b,len(i),[x.replace('crates/','') for x in i[:7]])
