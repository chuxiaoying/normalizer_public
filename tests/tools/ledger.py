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
from breakpoint_match import authorize
from coverage_intervals import common, effective, split_by, subtract, union
sites, authorized, mapping_audit, inventory=authorize(root,out)
marks=defaultdict(list)
for path,rows in sites.items():
    for _,how,loc,span,kind,name in rows:
        if (path,span,kind,name) in authorized:
            marks[path].append((how,loc,span,kind,name))
writer('panic-anchor-audit.tsv',['panic_kind','path','ledger_baseline','ledger_line','ledger_column','mapped_line','status'],mapping_audit)
sources={}
line_branch_witnesses=[]
rust_lexical_residues=[]
rust_pattern_residues=[]
rust_match_witnesses=[]
rust_try_witnesses=[]
def lines(path):
    if path not in sources:sources[path]=(root/path).read_text().splitlines()
    return sources[path]
def snippet(path,loc):
    a,b=loc
    txt=lines(path)[a[0]-1].encode()
    return txt[a[1]-1:b[1]-1 if a[0]==b[0] else None].decode('utf8','replace').strip()
def contains(outer,inner):return outer[0]<=inner[0] and inner[1]<=outer[1]
def byte_column(path, point):
    line, column = point
    return line, len(lines(path)[line - 1][:column - 1].encode()) + 1
rc={rel(f['filename']):f for f in json.loads((out/'rust.json').read_text())['data'][0]['files'] if ownrust(rel(f['filename']))}
byline=defaultdict(dict)
for line in (out/'rust.lcov').read_text().splitlines():
    if line.startswith('SF:'):file=rel(line[3:])
    elif line.startswith('DA:') and ownrust(file):
        l,n,*_=line[3:].split(',');byline[file][int(l)]=int(n)
rt=defaultdict(Counter);blind=[];excluded=[];strict_extra=[];by_panic=defaultdict(Counter);obligations=[]
directions={('let-false','false'),('if-true','true'),('if-false','false'),('match-guard','true'),('match-arm','true'),('checked-bool-true','true'),('checked-bool-false','false')}
for path,f in sorted(rc.items()):
    t=rt[path.removeprefix(rustprefix).split('/')[0]]
    # The Rust scanner reports Unicode character columns; LLVM uses UTF-8
    # byte columns. Keep scanner/registry coordinates unchanged and convert
    # the spans only at the point where we join them to LLVM coverage.
    fmarks = [
        (how, tuple(byte_column(path, p) for p in loc),
         tuple(byte_column(path, p) for p in span), kind, name)
        for how, loc, span, kind, name in marks[path]
    ]
    # An unguarded pattern in a proven direct-Panic arm does not execute
    # independent work. Guard and ordinary-arm coordinates are not included.
    terminals=[(span if how=='terminal' else loc,kind,name) for how,loc,span,kind,name in fmarks
               if how in {'terminal','panic-message','match-arm','panic-function','panic-block','panic-local'}]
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
    taken_on_line=defaultdict(list)
    for l,c,e,ec,yes,no,*_ in f['branches']:
        if yes or no:
            taken_on_line[l].append((c,e,ec,yes,no))
    pattern_lines=defaultdict(list)
    match_heads=defaultdict(list)
    macro_heads=defaultdict(list)
    try_operands=defaultdict(dict)
    for _,how,location,extent,_,_ in sites[path]:
        if how in {'rust-pattern','rust-empty-arm'}:
            (first,first_col),(last,last_col)=extent
            for line in range(first,last+1):
                lo=first_col if line==first else 1
                hi=last_col if line==last else len(lines(path)[line-1])+1
                pattern_lines[line].append((lo,hi,how))
        elif how=='rust-match-head':
            match_heads[location[0][0]].append(extent)
        elif how=='rust-matches-head':
            macro_heads[location[0][0]].append(extent)
        elif how == 'rust-try':
            token = tuple(byte_column(path, point) for point in location)
            try_operands[token[0][0]][token] = tuple(byte_column(path, point) for point in extent)
    executed_sites=sorted({(l,c) for l,c,n,has,entry,gap in f['segments'] if n and has and entry and not gap}
                          | {(l,c) for l,c,_,_,yes,no,*_ in f['branches'] if yes or no})
    for l,n in sorted(byline[path].items()):
        source_line=lines(path)[l-1]
        text=source_line.strip()
        first_col=len(source_line)-len(source_line.lstrip())+1
        last_col=len(source_line.rstrip())+1
        if not n and not taken_on_line[l] and text:
            form=None
            for lo,hi,how in pattern_lines[l]:
                if lo<=first_col<last_col<=hi:
                    form=how
                    break
                byte_lo=len(source_line[:lo-1].encode())+1
                byte_hi=len(source_line[:hi-1].encode())+1
                if zero[l] and all(byte_lo<=start[1]<end[1]<=byte_hi for start,end in zero[l]):
                    form=how
                    break
            if form:
                rust_pattern_residues.append([path,l,form,text])
                continue
        if not n and not taken_on_line[l] and macro_heads[l] and re.fullmatch(
                r'[)}]*\s*(?:(?:\|\||&&)\s*)?matches!\(', text):
            rust_pattern_residues.append([path,l,'rust-matches-head',text])
            continue
        runtime_heads=[]
        if re.fullmatch(r'(?:return\s+)?match\b.+\{',text):
            runtime_heads.extend(match_heads[l])
        if re.match(r'(?:(?:\|\||&&)\s*)?matches!\(',text):
            runtime_heads.extend(macro_heads[l])
        if not n and not taken_on_line[l]:
            for lo,hi in runtime_heads:
                idx=bisect.bisect_right(executed_sites,lo)
                if idx<len(executed_sites) and executed_sites[idx]<hi:
                    rust_match_witnesses.append([path,l,*executed_sites[idx]])
                    n=1
                    break
        if not n and not taken_on_line[l] and re.fullmatch(r'[ \t}\]\);,]+',source_line):
            rust_lexical_residues.append([path,l,source_line.strip()])
            continue
        if not n and not taken_on_line[l] and re.fullmatch(r'[ \t}\]\);,?]+', source_line):
            # LLVM's zero region at an isolated `?` counts the implicit
            # residual return. Use execution of its own AST operand for the
            # physical line, never the count of a neighboring expression.
            witnesses = []
            for segment in zero[l]:
                lo, hi = try_operands[l].get(segment, (None, None))
                if lo is None:
                    break
                index = bisect.bisect_left(executed_sites, lo)
                if index == len(executed_sites) or executed_sites[index] >= hi:
                    break
                witnesses.append([path, l, segment[0][1], *executed_sites[index]])
            else:
                if witnesses and len(witnesses) == text.count('?'):
                    rust_try_witnesses.extend(witnesses)
                    n = 1
        t['lines_total']+=1
        if n:t['lines_hit']+=1;continue
        if taken_on_line[l]:
            best=max(taken_on_line[l],key=lambda evidence: evidence[3]+evidence[4])
            line_branch_witnesses.append([path,l,*best])
            t['lines_hit']+=1;continue
        matches=[pure(seg) for seg in zero[l]]
        if matches and all(matches) and len({m[1] for m in matches})==1:
            t['lines_panic']+=1
            span,kind,name=matches[0]
            prefix=['rust-line',path,l,1,l,'','',0]
            excluded.append([*prefix,*span[0],kind,name])
            by_panic[kind]['rust-line']+=1
            if any(x[1]!='UNREACHABLE' for x in matches):
                strict_extra.append([*prefix,lines(path)[l-1].strip()])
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
            proof=next(((span,kind,name) for how,mapped,span,kind,name in fmarks if mapped==loc and (how,direction) in directions),None)
            if proof:
                t['branches_panic']+=1
                span,kind,name=proof
                by_panic[kind]['rust-branch']+=1
                exclusion=['rust-branch',path,l,c,e,ec,'1:'+direction,0,*span[0],kind,name]
                excluded.append(exclusion)
                if kind!='UNREACHABLE': strict_extra.append([*exclusion[:8],snippet(path,loc)])
            else:
                t['branches_blind']+=1
                blind.append(['rust-branch',path,l,c,e,ec,'1:'+direction,0,snippet(path,loc)])
v8=defaultdict(dict); profiles=defaultdict(set); direct=defaultdict(set); seen=Counter()
for line in gzip.open(out/'v8-own.ndjson.gz','rt'):
    for record in json.loads(line)['files']:
        path=record['file']
        if path not in tracked:continue
        seen[path]+=1
        for fn in record['functions']:
            ranges=fn['ranges']
            if not ranges:continue
            top=ranges[0]
            fk=(top['startOffset'],top['endOffset'],fn['functionName'])
            agg=v8[path].setdefault(fk,{'root_hit':False,'child':set()})
            agg['root_hit'] |= bool(top['count'])
            profile=tuple((r['startOffset'],r['endOffset'],bool(r['count'])) for r in ranges)
            # Positive root-only coarse data cannot fill unseen blocks.
            if fn.get('isBlockCoverage'):
                profiles[path,fk].add(profile)
                agg['child'].update((a,b) for a,b,_ in profile[1:])
jt=Counter(); v8_norm=[]; lexical_residue=[]
for path,funcs in sorted(v8.items()):
    raw=(root/path).read_text(); units=raw.encode('utf-16-le')
    starts=[0]
    for line in raw.splitlines(keepends=True):starts.append(starts[-1]+len(line.encode('utf-16-le'))//2)
    def coord(offset):
        l=bisect.bisect_right(starts,offset)-1
        return l+1,offset-starts[l]+1
    def excerpt(a,b):
        txt=units[a*2:min(b,a+140)*2].decode('utf-16-le','replace').splitlines()
        return txt[0].strip() if txt else ''
    def row(k,a,b,fk):
        return [k,path,*coord(a),*coord(b),repr(fk),0]
    def owner_children(fk):
        # Nested closures are followed independently, never credited to parent.
        a,b,_=fk
        return union((x,y) for x,y,_ in funcs if a<=x<y<=b and (x,y)!=(a,b))
    terms=[(a,b,p,kind,name) for how,(a,b),(p,_),kind,name in marks[path] if how in {'js-terminal','js-edge-terminal'}]
    fn_terms={(a,b):(p,kind,name) for how,(a,b),(p,_),kind,name in marks[path] if how=='js-fn-terminal'}
    for fk,agg in sorted(funcs.items()):
        a,b,_=fk; jt['js-function_total']+=1
        if agg['root_hit']:jt['js-function_hit']+=1
        elif (a,b) in fn_terms:
            start,kind,name=fn_terms[a,b]
            jt['js-function_panic']+=1
            by_panic[kind]['js-function']+=1
            excluded.append([*row('js-function',a,b,fk),*coord(start),kind,name])
            if kind!='UNREACHABLE':
                strict_extra.append([*row('js-function',a,b,fk),excerpt(a,b)])
        else:
            jt['js-function_blind']+=1
            blind.append([*row('js-function',a,b,fk),excerpt(a,b)])
        children=owner_children(fk)
        observed=list(subtract(union(agg['child']),children))
        touched=union(iv for profile in profiles[path,fk] for iv in effective(profile))
        yes=list(common(observed,touched)); no=list(subtract(observed,touched))
        # New V8 unit is a disjoint evidence interval, not the old raw block count.
        known=sum(y-x for x,y in observed)
        assert known==sum(y-x for x,y in yes+no),(path,fk)
        jt['js-block_total_utf16']+=known
        jt['js-block_hit_utf16']+=sum(y-x for x,y in yes)
        jt['js-block_hit']+=len(yes)
        jt['js-block_total']+=len(yes)
        declared_raw=len(agg['child'])
        if declared_raw:
            v8_norm.append([path,repr(fk),declared_raw,len(observed),len(yes),len(no),known])
        cuts=sorted({x for lo,hi,*_ in terms for x in (lo,hi)})
        for x,y in split_by(no,cuts):
            prefix=row('js-block',x,y,fk)
            content=units[x*2:y*2].decode('utf-16-le','replace')
            if re.fullmatch(r'[\s{};]*',content):
                jt['js-block_lexical_residue']+=1
                jt['js-block_lexical_residue_utf16']+=y-x
                jt['js-block_total_utf16']-=y-x
                lexical_residue.append([*prefix,'whitespace/braces/empty-statement delimiters only'])
                continue
            jt['js-block_total']+=1
            proof=next(((start,kind,name) for lo,hi,start,kind,name in terms if lo<=x<y<=hi),None)
            if proof:
                start,kind,name=proof
                jt['js-block_panic']+=1;jt['js-block_panic_utf16']+=y-x
                by_panic[kind]['js-block']+=1
                excluded.append([*prefix,*coord(start),kind,name])
                if kind!='UNREACHABLE':strict_extra.append([*prefix,excerpt(x,y)])
            else:
                jt['js-block_blind']+=1;jt['js-block_blind_utf16']+=y-x
                blind.append([*prefix,excerpt(x,y)])
writer('rust-pattern-residues.tsv',['path','line','form','source'],rust_pattern_residues)
writer('rust-match-witnesses.tsv',['path','line','witness_line','witness_column'],rust_match_witnesses)
writer('rust-try-witnesses.tsv', ['path', 'line', 'question_column', 'witness_line', 'witness_column'], rust_try_witnesses)
writer('rust-lexical-residues.tsv',['path','line','source'],rust_lexical_residues)
writer('rust-line-branch-witnesses.tsv',['path','line','column','end_line','end_column','true_count','false_count'],line_branch_witnesses)
writer('v8-normalization.tsv',['path','function','raw_intervals','disjoint_measured','hit','residual_before_exclusions','measured_utf16_units'],v8_norm)
head=['metric','path','start_line','start_col','end_line','end_col','direction_or_function','count']
writer('v8-lexical-residues.tsv',head+['reason'],lexical_residue)
writer('blindspots.tsv',head+['anchor'],blind)
writer('blindspots-unreachable-only.tsv',head+['anchor'],sorted(blind+strict_extra,key=lambda x:(x[1],x[2],x[3],x[0])))
writer('panic-exclusions.tsv',head+['panic_line','panic_col','panic_kind','terminal'],excluded)
writer('panic-obligations.tsv',['kind','path','mapped_start','mapped_end','terminal','obligation'],(
    [kind,path,str(span[0]),str(span[1]),name,
     'retain reachable diagnostic/budget behavior; never exclude surrounding condition']
    for path,span,kind,name in sorted(authorized,key=str) if kind in {'CAPACITY','NOT_SUPPORT'}))
ks=['lines_total','lines_hit','lines_panic','lines_blind','branches_total','branches_hit','branches_panic','branches_blind']
writer('rust-summary.tsv',['crate']+ks,([name]+[m[k] for k in ks] for name,m in sorted(rt.items())))
writer('js-seen.tsv',['path','profile_records'], sorted(seen.items()))
unmeasured=[]
for path in sorted(tracked):
    if ownrust(path) and path not in rc:
        kind='rust-runtime-not-mapped' if any(row[1]=='rust-runtime-body' for row in sites[path]) else 'rust-declarations-not-mapped'
        unmeasured.append((kind,path))
    elif path.startswith('implementation/tools/') and path.endswith(('.mjs','.js','.cjs')) and path not in seen:
        unmeasured.append(('node-not-loaded',path))
writer('not-in-measurement.tsv',['scope','path'],unmeasured)
tap=(out/'e2e.tap').read_text(errors='replace')
stat=lambda k: next((int(m) for m in reversed(re.findall(r'^(?:#|ℹ) '+k+r' (\d+)\s*$',tap,re.M))),None)
summary=dict(expected_cases=json.loads((out/'expected-cases.json').read_text())['count'], panic_inventory=dict(inventory), panic_exclusions={k:dict(v) for k,v in by_panic.items()}, strict_extra=dict(Counter(v[0] for v in strict_extra)),baseline=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root).decode().strip(),
             e2e={k:stat(k) for k in ['tests','pass','fail','skipped','cancelled','todo']},
             runner_exit=int((out/'e2e.exit').read_text()) if (out/'e2e.exit').exists() else None,
             rust_files=len(rc),rust=dict(sum(rt.values(),Counter())),v8=dict(jt),v8_files=len(v8))
print(json.dumps(summary,ensure_ascii=False,indent=2))
(out/'summary.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2)+'\n')
