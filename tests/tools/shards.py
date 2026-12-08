"""Run the unchanged registered E2E entry in disjoint subsets and retain each TAP."""
import concurrent.futures
import json
import os
import re
import subprocess
import sys
import time
from collections import Counter, defaultdict
from pathlib import Path

root,out,catalog=map(Path,sys.argv[1:4])
count=int(sys.argv[4])
titles=json.loads(catalog.read_text())['titles']
assert 0 < count <= len(titles)
workers=int(os.environ.get('NORMALIZER_REPLAY_WORKERS',count))
assert 0 < workers <= count

def past_durations(tap):
    durations={}
    start=None
    for line in tap.read_text().splitlines():
        if match:=re.fullmatch(r'(?:ok|not ok) (\d+) - (.*)',line):
            ordinal,title=match.groups()
            start=int(ordinal),title.replace('\\#','#')
        elif start and (match:=re.fullmatch(r'\s+duration_ms: (\d+(?:\.\d+)?)',line)):
            durations[start]=max(float(match[1]),1)
            start=None
    return durations

def partition(case_titles, nshards, durations):
    by_title=defaultdict(list)
    for order,title in enumerate(case_titles,1):
        by_title[title].append((order,title))
    loads=[0.0]*nshards
    groups=[[] for _ in range(nshards)]
    weights={
        title:sum(durations.get(case,1) for case in group)
        for title,group in by_title.items()
    }
    for title in sorted(by_title,key=lambda name: -weights[name]):
        index=min(range(nshards),key=loads.__getitem__)
        groups[index].extend(by_title[title])
        loads[index]+=weights[title]
    return [sorted(group) for group in groups]

durations=past_durations(Path(sys.argv[5])) if len(sys.argv)>5 else {}
groups=partition(titles,count,durations)
output=out/'shards'
output.mkdir()

def run(index):
    started=time.monotonic()
    group=groups[index]
    if not group: return {}
    names=list(dict.fromkeys(title for _,title in group))
    pattern='^(?:'+'|'.join(map(re.escape,names))+')$'
    raw=output/f'{index:02d}.tap'
    with raw.open('w') as log:
        rc=subprocess.run(['node','--test','--test-reporter=tap','--test-name-pattern='+pattern,
            'tests/tools/business_examples.test.mjs'],cwd=root,stdout=log,stderr=subprocess.STDOUT).returncode
    lines=raw.read_text().splitlines()
    entries={}
    matched=[]
    for index_line,line in enumerate(lines):
        if result:=re.fullmatch(r'(ok|not ok) (\d+) - (.*)',line):
            status,number,title=result.groups()
            number=int(number)
            assert number==len(matched)+1 and number<=len(group),(index,number,title)
            ordinal,expected=group[number-1]
            assert title.replace('\\#','#')==expected,(index,number,title,expected)
            matched.append(status)
            last=index_line+1
            if last<len(lines) and lines[last]=='  ---':
                while last<len(lines) and lines[last]!='  ...':last+=1
                assert last<len(lines)
                last+=1
            entries[ordinal]=(status,title,'\n'.join(lines[index_line+1:last]))
    totals={key:int(value) for key,value in
        re.findall(r'^# (tests|pass|fail|skipped|cancelled|todo) (\d+)$','\n'.join(lines),re.M)}
    c=Counter(matched)
    expected_totals={'tests':len(group),'pass':c['ok'],'fail':c['not ok'],'skipped':0,'cancelled':0,'todo':0}
    assert len(entries)==len(group) and expected_totals==totals and rc==int(bool(c['not ok'])),(index,len(entries),len(group),totals,rc)
    print(json.dumps({'shard':index,'elapsed_s':round(time.monotonic()-started,2),**totals}),file=sys.stderr,flush=True)
    return entries

all_entries={}
with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
    for entries in pool.map(run,range(count)):
        assert not (all_entries.keys()&entries.keys())
        all_entries.update(entries)
assert set(all_entries)==set(range(1,len(titles)+1))
print('TAP version 13')
passing=0
for ordinal,(status,title,detail) in sorted(all_entries.items()):
    print(f'# Subtest: {title}')
    print(f'{status} {ordinal} - {title}')
    if detail: print(detail)
    passing+=status=='ok'
failed=len(titles)-passing
print(f'1..{len(titles)}')
for name,num in [('tests',len(titles)),('pass',passing),('fail',failed),('skipped',0),('cancelled',0),('todo',0)]:
    print(f'# {name} {num}')
sys.exit(int(bool(failed)))
