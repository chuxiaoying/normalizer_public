"""Authorize source terminal spans only at current, governed ledger anchors."""
import bisect
import csv
import re
import subprocess
from collections import Counter, defaultdict
from pathlib import Path

TYPES = {'UNREACHABLE', 'NOT_SUPPORT', 'CAPACITY', 'UNEXPECTED'}

def check_baselines(root, ledger):
    with ledger.open() as f:
        rows = csv.DictReader(f, delimiter='\t')
        baselines = {row['baseline'] for row in rows
                     if row['class'] == 'Panic' and row['category'] in TYPES
                     and row['disposition'] == 'governed'}
    for ref in sorted(baselines):
        if not re.fullmatch(r'[0-9a-f]{7,40}', ref):
            raise ValueError(f'断点账本的基线不是提交 SHA：{ref!r}')
        if subprocess.run(['git', 'cat-file', '-e', f'{ref}^{{commit}}'], cwd=root,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode:
            raise ValueError(f'缺少断点账本基线 {ref}，无法核对 Panic 源坐标。'
                             f'请先取回提交，例如 git fetch origin {ref}，再继续测控。')

def read_sites(out):
    for row in (out/'panic-spans.tsv').read_text().splitlines():
        path, mapping, *tail = row.split('\t')
        l,c,e,ec,pl,pc,pe,pec = map(int, tail[:8])
        yield (path, mapping, ((l,c),(e,ec)), ((pl,pc),(pe,pec)), *tail[8:])
    for row in (out/'js-panic-spans.tsv').read_text().splitlines():
        path,start,end,call,endcall,kind,name,*mapping = row.split('\t')
        yield (path,(mapping or ['js-terminal'])[0],(int(start),int(end)),(int(call),int(endcall)),kind,name)

def inventory_present(counts):
    return sum(counts.values())>0

def authorize(root, out):
    check_baselines(root, out/'final-breakpoints.tsv')
    sites=defaultdict(list)
    for record in read_sites(out): sites[record[0]].append(record)
    messages={(path,span,kind,name) for path,rows in sites.items()
              for _,how,_,span,kind,name in rows if how=='panic-message'}
    ledger_counts=Counter()
    tracked=set(subprocess.check_output(['git','ls-files','-z'],cwd=root).decode().split('\0'))
    current=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
    changed=set(subprocess.check_output(['git','diff','--name-only','-z','HEAD','--'],cwd=root).decode().split('\0'))
    def mapping(ref, path, line):
        if ref==current and path not in changed:
            return line
        if not re.fullmatch(r"[0-9a-fA-F]{7,40}",ref):return None
        key=(ref,path)
        if key not in diffs:
            diffs[key]=None
            try:
                subprocess.check_output(['git','cat-file','-e',f'{ref}:{path}'], cwd=root, stderr=subprocess.DEVNULL)
                content=subprocess.check_output(['git','diff','--no-ext-diff','--no-renames','--unified=0',ref,'--',path],cwd=root).decode()
                diffs[key]=[tuple(int(x) if x else 1 for x in a) for a in re.findall(r'^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@', content,re.M)]
            except subprocess.CalledProcessError:pass
        hunks=diffs[key]
        if hunks is None:return None
        delta=0
        for p,n,q,m in hunks:
            if n==0 and line<=p:break
            if n and line<p:break
            if n and p<=line<p+n:return None
            delta += m-n
        return line+delta
    authorizations=set(); audit=[];diffs={};jsstarts={}
    def js_coord(path, offset):
        if path not in jsstarts:
            starts=[0]
            for l in (root/path).read_text().splitlines(keepends=True):
                starts.append(starts[-1]+len(l.encode('utf-16-le'))//2)
            jsstarts[path]=starts
        a=jsstarts[path];i=bisect.bisect_right(a,offset)-1
        return i+1,offset-a[i]+1
    with (out/'final-breakpoints.tsv').open() as f:
        table=csv.DictReader(f,delimiter='\t')
        need={'baseline','class','category','path','line','column','disposition'}
        if not need.issubset(table.fieldnames or []):
            raise ValueError(f'Unsupported final breakpoint schema: {table.fieldnames}')
        for d in table:
            if d['class']!='Panic' or d['category'] not in TYPES:continue
            path,kind=d['path'],d['category'];line,col=int(d['line']),int(d['column'])
            ledger_counts[kind]+=1
            new=mapping(d['baseline'],path,line) if path in tracked else None
            found=set(); exact=set(); conditional=set()
            status='not-approved' if d['disposition']!='governed' else 'stale-or-no-exact-terminal'
            if d['disposition']=='governed' and new is not None:
                for site in sites[path]:
                    _,how,_,span,k,name=site
                    if k!=kind:continue
                    start,end=tuple(js_coord(path,off) for off in span) if how in {'js-terminal','js-fn-terminal','js-edge-terminal'} else span
                    if how in {'conditional', 'panic-message'}:
                        if start<=(new,col)<end:conditional.add((span,k,name))
                    elif start<=(new,col)<end:
                        found.add((span,k,name))
                        if start==(new,col):
                            exact.add((span,k,name))
                if exact:
                    found=exact
                if len(found)==1:
                    span,k,name=next(iter(found))
                    authorizations.add((path,span,k,name))
                    status='mapped'
                elif len(found)>1:
                    status='ambiguous'
                elif len(conditional)==1:
                    span,k,name=next(iter(conditional))
                    key=(path,span,k,name)
                    if key in messages:
                        authorizations.add(key)
                        status='mapped-panic-message-only'
                    else:
                        status='conditional-not-exempt'
            audit.append([kind,path,d['baseline'],line,col,new or '',status])
    if not inventory_present(ledger_counts):raise ValueError("No categorized Panic rows in final breakpoint ledger")
    return sites,authorizations,audit,ledger_counts


if __name__ == '__main__':
    import sys
    try:
        check_baselines(*(Path(arg).resolve() for arg in sys.argv[1:]))
    except ValueError as error:
        sys.exit(str(error))
