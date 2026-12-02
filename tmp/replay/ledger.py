import bisect,csv,gzip,json,re,subprocess,sys
from collections import Counter,defaultdict
from pathlib import Path
root,out=map(lambda p:Path(p).resolve(),sys.argv[1:3])
tracked=set(subprocess.check_output(['git','ls-files','-z'],cwd=root).decode().split('\0'))
rustprefix='implementation/packages/normalizer/crates/'
def rel(path):return path.removeprefix(str(root)+'/')
def ownrust(path):return path in tracked and path.startswith(rustprefix) and '/src/' in path and path.endswith('.rs')
def writer(name,header,rows):
    with (out/name).open('w',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(header);w.writerows(rows)
marks=defaultdict(list)
for row in (out/'panic-spans.tsv').read_text().splitlines():
    path,typ,*xs=row.split('\t',11)
    l,c,e,ec,pl,pc,pe,pec=map(int,xs[:8])
    marks[path].append((typ,((l,c),(e,ec)),((pl,pc),(pe,pec)),xs[8],xs[9]))
sources={}
def lines(path):
    if path not in sources:sources[path]=(root/path).read_text().splitlines()
    return sources[path]
def snippet(path,loc):
    a,b=loc
    txt=lines(path)[a[0]-1].encode()
    return txt[a[1]-1:b[1]-1 if a[0]==b[0] else None].decode('utf8','replace').strip()
def contains(outer,inner):return outer[0]<=inner[0] and inner[1]<=outer[1]
rc={rel(f['filename']):f for f in json.loads((out/'rust.json').read_text())['data'][0]['files'] if ownrust(rel(f['filename']))}
byline=defaultdict(dict)
for line in (out/'rust.lcov').read_text().splitlines():
    if line.startswith('SF:'):file=rel(line[3:])
    elif line.startswith('DA:') and ownrust(file):
        l,n,*_=line[3:].split(',');byline[file][int(l)]=int(n)
rt=defaultdict(Counter);blind=[];excluded=[]
directions={('let-false','false'),('if-true','true'),('if-false','false'),('match-guard','true'),('match-arm','true'),('short-true','true'),('short-false','false')}
for path,f in sorted(rc.items()):
    t=rt[path.removeprefix(rustprefix).split('/')[0]];fmarks=marks[path]
    terminals=[(span,mac,msg) for kind,_,span,mac,msg in fmarks if kind=='macro']
    zero=defaultdict(list)
    for current,nxt in zip(f['segments'],f['segments'][1:]):
        l,c,n,has,_,gap=current; el,ec=nxt[:2]
        if not has or n or gap:continue
        for k in range(l,el+1):
            if k>len(lines(path)):continue
            line=lines(path)[k-1].encode()
            a,b=(c if k==l else 1),(ec if k==el else len(line)+1)
            if a<b and line[a-1:b-1].strip():zero[k].append(((k,a),(k,b)))
    def pure(seg):
        for span,mac,msg in terminals:
            if contains(span,seg):return span,mac,msg
            if span[0]<=seg[0]<span[1] and seg[1][0]==span[1][0]:
                tail=lines(path)[seg[1][0]-1].encode()[span[1][1]-1:seg[1][1]-1].strip()
                if tail in (b'',b';',b','):return span,mac,msg
    for l,n in sorted(byline[path].items()):
        t['lines_total']+=1
        if n:t['lines_hit']+=1;continue
        matches=[pure(seg) for seg in zero[l]]
        if matches and all(matches):
            t['lines_panic']+=1
            span,mac,msg=matches[0]
            excluded.append(['rust-line',path,l,1,l,'','',0,*span[0],mac,msg])
        else:
            t['lines_blind']+=1
            blind.append(['rust-line',path,l,1,l,'','',0,lines(path)[l-1].strip()])
    branches=defaultdict(lambda:[0,0])
    for l,c,e,ec,yes,no,*_ in f['branches']:
        point=branches[l,c,e,ec];point[0]+=yes;point[1]+=no
    for (l,c,e,ec),vals in sorted(branches.items()):
        loc=((l,c),(e,ec))
        for direction,n in zip(('true','false'),vals):
            t['branches_total']+=1
            if n:t['branches_hit']+=1;continue
            proof=next(((span,mac,msg) for kind,mapped,span,mac,msg in fmarks if mapped==loc and (kind,direction) in directions),None)
            if proof:
                t['branches_panic']+=1
                span,mac,msg=proof
                excluded.append(['rust-branch',path,l,c,e,ec,'1:'+direction,0,*span[0],mac,msg])
            else:
                t['branches_blind']+=1
                blind.append(['rust-branch',path,l,c,e,ec,'1:'+direction,0,snippet(path,loc)])
jsp=defaultdict(list)
for line in (out/'js-panic-spans.tsv').read_text().splitlines():
    p,s,e,a,b,msg=line.split('\t',5);jsp[p].append((int(s),int(e),int(a),int(b),msg))
v8=defaultdict(dict); profiles=defaultdict(set); seen=Counter()
def hit_intervals(profile):
    cuts=defaultdict(lambda:[[],[]])
    for idx,(s,e,hit) in enumerate(profile):
        if s<e:cuts[s][0].append(idx);cuts[e][1].append(idx)
    active=set();prev=None
    for edge,(starting,ending) in sorted(cuts.items()):
        if prev is not None and active and profile[max(active)][2]:yield prev,edge
        active.difference_update(ending); active.update(starting); prev=edge
def union_intervals(intervals):
    joined=[]
    for a,b in sorted(set(intervals)):
        if joined and joined[-1][1]>=a:joined[-1]=(joined[-1][0],max(joined[-1][1],b))
        else:joined.append((a,b))
    return joined
for line in gzip.open(out/'v8-own.ndjson.gz','rt'):
    for record in json.loads(line)['files']:
        path=record['file']
        if path not in tracked:continue
        seen[path]+=1
        for fn in record['functions']:
            rr=fn['ranges']; top=rr[0]
            fk=(top['startOffset'],top['endOffset'],fn['functionName'])
            agg=v8[path].setdefault(fk,defaultdict(lambda:[0,0]))
            if top['count'] and fn.get('isBlockCoverage'):
                profiles[path,fk].add(tuple((r['startOffset'],r['endOffset'],bool(r['count'])) for r in rr))
            for i,r in enumerate(rr):
                k=(r['startOffset'],r['endOffset'],i==0)
                stat=agg[k];stat[0]+=r['count'];stat[1]+=1
jt=Counter()
for path,funcs in sorted(v8.items()):
    raw=(root/path).read_text();units=raw.encode('utf-16-le')
    ln=[0]
    for line in raw.splitlines(keepends=True):ln.append(ln[-1]+len(line.encode('utf-16-le'))//2)
    def coord(x):
        l=bisect.bisect_right(ln,x)-1;return l+1,x-ln[l]+1
    for fk,rr in sorted(funcs.items()):
        anyzero=any(not top and not n for (_,_,top),(n,samples) in rr.items())
        intervals=union_intervals(iv for shape in profiles[path,fk] for iv in hit_intervals(shape)) if anyzero else []
        for (s,e,top),(n,samples) in sorted(rr.items()):
            k='js-function' if top else 'js-block';jt[k+'_total']+=1
            if n:jt[k+'_hit']+=1;continue
            if not top and any(a<=s<e<=b for a,b in intervals):
                jt[k+'_hit']+=1;jt[k+'_hit_from_covering_range']+=1;continue
            l,c=coord(s);el,ec=coord(e)
            proof=next(((a,msg) for low,hi,a,b,msg in jsp[path] if low<=s<e<=hi),None) if not top else None
            if proof:
                jt[k+'_panic']+=1
                p,msg=proof
                excluded.append([k,path,l,c,el,ec,repr(fk),0,*coord(p),'throw-invariant',msg]);continue
            jt[k+'_blind']+=1
            txt=units[s*2:min(e,s+140)*2].decode('utf-16-le','replace').splitlines()
            blind.append([k,path,l,c,el,ec,repr(fk),0,txt[0].strip() if txt else ''])
writer('blindspots.tsv',['metric','path','start_line','start_col','end_line','end_col','direction_or_function','count','anchor'],blind)
writer('panic-exclusions.tsv',['metric','path','start_line','start_col','end_line','end_col','direction_or_function','count','panic_line','panic_col','terminal','reason'],excluded)
ks=['lines_total','lines_hit','lines_panic','lines_blind','branches_total','branches_hit','branches_panic','branches_blind']
writer('rust-summary.tsv',['crate']+ks,([name]+[m[k] for k in ks] for name,m in sorted(rt.items())))
writer('js-seen.tsv',['path','profile_records'], sorted(seen.items()))
writer('not-in-measurement.tsv',['scope','path'],([('rust-not-mapped' if ownrust(p) else 'node-not-loaded'),p] for p in sorted(tracked)
       if (ownrust(p) and p not in rc) or (p.startswith(('implementation/tools/frontend/','implementation/tools/cli/','implementation/tools/scenarios/')) and p.endswith(('.mjs','.js','.cjs')) and p not in seen)))
tap=(out/'e2e.tap').read_text(errors='replace')
stat=lambda k: next((int(m) for m in reversed(re.findall(r'^(?:#|ℹ) '+k+r' (\d+)\s*$',tap,re.M))),None)
summary=dict(baseline=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root).decode().strip(),
             e2e={k:stat(k) for k in ['tests','pass','fail','skipped','cancelled','todo']},
             runner_exit=int((out/'e2e.exit').read_text()) if (out/'e2e.exit').exists() else None,
             rust_files=len(rc),rust=dict(sum(rt.values(),Counter())),v8=dict(jt),v8_files=len(v8))
print(json.dumps(summary,ensure_ascii=False,indent=2))
(out/'summary.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2)+'\n')
