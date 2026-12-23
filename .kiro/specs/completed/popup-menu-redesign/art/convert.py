"""原本の SVG から 16×16 の 1 色の図形を取り出す。

使い方: 出力先のフォルダで `python <この場所>/convert.py a1 d1 e1 f2`。
今のフォルダに icons.json（図形）と cmp.html（上＝元の重ね塗り・下＝1 色）を書く。
"""
import re,json,sys
from pathlib import Path
GAP=40
def load(fn):
    s=open(fn,encoding='utf-8').read(); W,H=map(float,re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"',s).groups()); out=[]
    for tag in re.findall(r'<path[^>]*>',s):
        d=re.search(r' d="([^"]*)"',tag)[1]; f=re.search(r'fill="rgb\((\d+),(\d+),(\d+)\)"',tag); t=re.search(r'translate\(([-\d.]+),\s*([-\d.]+)\)',tag)
        tx,ty=(float(t[1]),float(t[2])) if t else (0,0)
        toks=re.findall(r'[A-Za-z]|-?\d*\.?\d+(?:e-?\d+)?',d); segs=[];n=0;c=None
        while n<len(toks):
            if toks[n].isalpha(): c=toks[n];n+=1
            if c in 'zZ': segs.append(('z',[])); continue
            k={'M':2,'L':2,'C':6}[c]; v=[float(x) for x in toks[n:n+k]]; n+=k
            segs.append((c,[x+(tx if i%2==0 else ty) for i,x in enumerate(v)]))
        xs=[x for _,v in segs for x in v[0::2]]; ys=[y for _,v in segs for y in v[1::2]]
        b=(min(xs),min(ys),max(xs),max(ys))
        if b[2]-b[0]>W*.9 and b[3]-b[1]>H*.9: continue
        out.append(dict(segs=segs,b=b,lum=int(f[1])))
    return out
def groups(ps):
    g=[]
    for p in ps:
        m=[p];b=p['b'];rest=[]
        for q in g:
            c=q[0]
            if b[0]-GAP<c[2] and c[0]<b[2]+GAP and b[1]-GAP<c[3] and c[1]<b[3]+GAP:
                m=q[1]+m; b=(min(b[0],c[0]),min(b[1],c[1]),max(b[2],c[2]),max(b[3],c[3]))
            else: rest.append(q)
        g=rest+[(b,m)]
    g.sort(key=lambda q:(q[0][1]+q[0][3])/2); rows=[]
    for q in g:
        cy=(q[0][1]+q[0][3])/2
        if rows and abs(cy-rows[-1][0])<200: rows[-1][1].append(q)
        else: rows.append((cy,[q]))
    return [q for r in rows for q in sorted(r[1],key=lambda q:q[0][0])]
def d_of(m,b,box=15.0):
    k=box/max(b[2]-b[0],b[3]-b[1]); ox=8-k*(b[0]+b[2])/2; oy=8-k*(b[1]+b[3])/2
    f=lambda v:' '.join(('%.2f'%(x*k+(ox if i%2==0 else oy))).rstrip('0').rstrip('.') for i,x in enumerate(v))
    return [(''.join(c+f(v) for c,v in p['segs']),p['lum']) for p in m],k
if __name__=='__main__':
    res={}
    for f in sys.argv[1:]:
        for i,(b,m) in enumerate(groups(load(Path(__file__).with_name(f'{f}.svg')))):
            ds,k=d_of(m,b); res[f'{f}_{i}']=dict(d=''.join(x for x,_ in ds),layers=ds,lums=[l for _,l in ds]); print(f,i,len(m),'lum',sorted(set(l for _,l in ds)),'len',len(res[f'{f}_{i}']['d']),'w/h %.2f'%((b[2]-b[0])/(b[3]-b[1])))
    json.dump(res,open('icons.json','w'))
    h="<body style='margin:0;background:#fff'><style>svg{position:absolute}</style>"
    for j,r in enumerate(res.values()):
        x=(j%10)*128; y=(j//10)*256
        h+=f"<svg style='left:{x}px;top:{y}px' width=128 height=128 viewBox='0 0 16 16'>"+''.join(f"<path d='{d}' fill='rgb({l},{l},{l})'/>" for d,l in r['layers'])+"</svg>"
        h+=f"<svg style='left:{x}px;top:{y+128}px' width=128 height=128 viewBox='0 0 16 16'><path fill-rule='evenodd' d='{r['d']}'/></svg>"
    open('cmp.html','w').write(h)
