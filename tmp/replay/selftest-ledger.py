"""Assembly smoke test, no compiler or E2E invocation."""
import csv
import gzip
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

scripts=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as tmp:
    base=Path(tmp).resolve();root=base/'test-repo';out=base/'test-output'
    root.mkdir();out.mkdir()
    def git(*args):
        return subprocess.check_output(['git','-C',str(root),*args],text=True).strip()
    git('init','-q')
    git('config','user.name','Fixture')
    git('config','user.email','fixture@example.invalid')
    rust='implementation/packages/normalizer/crates/payload/src/verify.rs'
    js='implementation/tools/frontend/smoke.mjs'
    source='fn f() {\n    normalizer_feedback::unreachable!("missing");\n    normalizer_feedback::capacity("limit");\n    ordinary();\n    normalizer_feedback::unexpected("unexpected");\n    normalizer_feedback::raise(PanicKind::NotSupport, "no", None, None);\n    normalizer_feedback::assert_invariant!(\n        a && b,\n        "failure only"\n    );\n    match x { Err(cause) => normalizer_feedback::unreachable!("reason: {cause:?}"), Ok(v) => work(v) };\n}\nfn witness() { if reached() {} }\nfn pattern_residue() {\n    match x {\n        None\n        | Some(_) => {\n            work();\n        }\n    }\n}\n'
    js_source="if (held) panic.capacity('full'); else normal();\nfunction stop() { panic.unexpected('only'); }\n"
    fn_start=js_source.index('function stop')
    fn_end=len(js_source.rstrip())
    stop_start=js_source.index('panic.unexpected')
    stop_end=js_source.index(';',stop_start)
    for path,data in ((rust,source),(js,js_source)):
        p=root/path;p.parent.mkdir(parents=True,exist_ok=True);p.write_text(data)
    git('add','.');git('commit','-qm','source')
    sha=git('rev-parse','HEAD')
    # Move the entire file through an insertion to exercise exact hunk remapping.
    (root/rust).write_text('// note\n'+source)
    git('commit','-qam','move anchors')
    (out/'expected-sha.txt').write_text(git('rev-parse','HEAD')+'\n')
    with (out/'final-breakpoints.tsv').open('w') as f:
        w=csv.writer(f,delimiter='\t')
        w.writerow('baseline class category path line column disposition'.split())
        w.writerows([[sha,'Panic','UNREACHABLE',rust,2,5,'governed'],[sha,'Panic','CAPACITY',rust,3,5,'governed'],
                     [sha,'Panic','CAPACITY',js,1,11,'governed'],[sha,'Panic','UNEXPECTED',rust,5,5,'governed'],[sha,'Panic','NOT_SUPPORT',rust,6,5,'governed'],[sha,'Panic','UNREACHABLE',rust,7,5,'governed'],
                     [sha,'Panic','UNREACHABLE',rust,11,29,'governed'],
                     [sha,'Panic','UNEXPECTED',js,2,stop_start-fn_start+1,'governed']])
    unreach_end=len(source.splitlines()[1]); cap_end=len(source.splitlines()[2]); unexp_end=len(source.splitlines()[4]); unsupported_end=len(source.splitlines()[5])
    arm=source.splitlines()[10]
    pat_start=arm.index('Err(')+1
    pat_end=arm.index(' =>')+1
    call_start=arm.index('normalizer_feedback::unreachable')+1
    call_end=arm.index(', Ok')+1
    pattern_end=source.splitlines()[16].index(' =>')+1
    (out/'panic-spans.tsv').write_text(
        f'{rust}\tterminal\t3\t5\t3\t{unreach_end}\t3\t5\t3\t{unreach_end}\tUNREACHABLE\tunreachable\n'
        f'{rust}\tterminal\t4\t5\t4\t{cap_end}\t4\t5\t4\t{cap_end}\tCAPACITY\tcapacity\n'
        f'{rust}\tif-true\t2\t4\t2\t7\t3\t5\t3\t{unreach_end}\tUNREACHABLE\tunreachable\n'
        f'{rust}\tif-true\t5\t5\t5\t13\t4\t5\t4\t{cap_end}\tCAPACITY\tcapacity\n'
        f'{rust}\tterminal\t6\t5\t6\t{unexp_end}\t6\t5\t6\t{unexp_end}\tUNEXPECTED\tunexpected\n'
        f'{rust}\tif-false\t5\t6\t5\t14\t6\t5\t6\t{unexp_end}\tUNEXPECTED\tunexpected\n'
        f'{rust}\tterminal\t7\t5\t7\t{unsupported_end}\t7\t5\t7\t{unsupported_end}\tNOT_SUPPORT\traise\n'
        f'{rust}\tif-true\t7\t5\t7\t9\t7\t5\t7\t{unsupported_end}\tNOT_SUPPORT\traise\n'
        f'{rust}\tconditional\t8\t5\t11\t6\t8\t5\t11\t6\tUNREACHABLE\tassert_invariant\n'
        f'{rust}\tpanic-message\t10\t9\t10\t23\t8\t5\t11\t6\tUNREACHABLE\tassert_invariant\n'
        f'{rust}\tmatch-arm\t12\t{pat_start}\t12\t{pat_end}\t12\t{call_start}\t12\t{call_end}\tUNREACHABLE\tunreachable\n'
        f'{rust}\tterminal\t12\t{call_start}\t12\t{call_end}\t12\t{call_start}\t12\t{call_end}\tUNREACHABLE\tunreachable\n'
        f'{rust}\trust-pattern\t17\t9\t18\t{pattern_end}\t17\t9\t18\t{pattern_end}\tSYNTAX\trust-pattern\n')
    a=js_source.index('panic');b=js_source.index(';')+1;c=js_source.index('normal')
    (out/'js-panic-spans.tsv').write_text(
        f'{js}\t{a}\t{b}\t{a}\t{b-1}\tCAPACITY\tpanic.capacity\n'
        f'{js}\t{fn_start}\t{fn_end}\t{stop_start}\t{stop_end}\tUNEXPECTED\tpanic.unexpected\tjs-fn-terminal\n')
    (out/'rust.json').write_text(json.dumps({'data':[{'files':[{'filename':str(root/rust),
        'branches':[[2,4,2,7,0,1],[5,5,5,13,0,1],[5,6,5,14,1,0],[5,8,5,12,0,1],[7,5,7,9,0,1],[7,11,7,15,0,1],[14,19,14,28,1,1]],
        'segments':[[l,c1,count,flag,True,False] for l,c1,count,flag in
                    [(3,5,0,True),(3,unreach_end+1,0,False),(4,5,0,True),(4,cap_end+1,0,False),(5,5,1,True),(5,15,0,False),(6,5,0,True),(6,unexp_end+1,0,False),(9,9,0,True),(9,16,0,False),(10,9,0,True),(10,23,0,False),(12,pat_start,0,True),(12,pat_end,0,False),(12,call_start,0,True),(12,call_end,0,False),(18,11,0,True),(18,15,0,False),(19,13,0,True),(19,19,0,False)]]}]}]}))
    (out/'rust.lcov').write_text(f'SF:{root/rust}\nDA:3,0\nDA:4,0\nDA:5,1\nDA:6,0\nDA:9,0\nDA:10,0\nDA:12,0\nDA:13,0\nDA:14,0\nDA:18,0\nDA:19,0\n')
    with gzip.open(out/'v8-own.ndjson.gz','wt') as f:
        rr=lambda x,y,n:{'startOffset':x,'endOffset':y,'count':n}
        f.write(json.dumps({'files':[{'file':js,'functions':[{'functionName':'','isBlockCoverage':True,
                'ranges':[rr(0,len(js_source),1),rr(a,c+8,0),rr(c,c+8,1)]},
                {'functionName':'stop','isBlockCoverage':True,'ranges':[rr(fn_start,fn_end,0)]}]}]})+'\n')
    (out/'e2e.tap').write_text('# tests 1\n# pass 0\n# fail 1\n# skipped 0\n# cancelled 0\n# todo 0\n')
    (out/'e2e.exit').write_text('1\n')
    (out/'expected-cases.json').write_text('{"count":1}\n')
    python=sys.executable
    for file,args in [('ledger.py',[root,out]),('report.py',[out])]:
        subprocess.run([python,scripts/file,*args],check=True,stdout=subprocess.DEVNULL)
    q=json.loads((out/'summary.json').read_text())
    assert q['panic_exclusions']=={'UNREACHABLE':{'rust-line':3,'rust-branch':1},'CAPACITY':{'rust-line':1,'rust-branch':1,'js-block':1},'UNEXPECTED':{'rust-line':1,'rust-branch':1,'js-function':1},'NOT_SUPPORT':{'rust-branch':1}},q
    assert (out/'rust-lexical-residues.tsv').read_text().endswith(f'{rust}\t13\t}}\n')
    assert (out/'rust-pattern-residues.tsv').read_text().endswith(f'{rust}\t18\trust-pattern\t| Some(_) => {{\n')
    assert q['rust']['lines_blind']==2 and q['rust']['lines_hit']==2,q  # assertion condition remains a blind line
    assert q['strict_extra']=={'rust-line':2,'rust-branch':3,'js-block':1,'js-function':1},q
    assert q['rust']['branches_blind']==2 and q['v8']['js-block_blind']==1,q
print('ledger assembly self-test passed')
