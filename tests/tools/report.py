import csv,json,os,shutil,sys
from collections import Counter
from pathlib import Path
p=Path(sys.argv[1]);focus=os.environ.get('NORMALIZER_E2E_CASE');q=json.loads((p/'summary.json').read_text());e=q['e2e'];r=q['rust'];j=q['v8']
assert q['baseline']==(p/'expected-sha.txt').read_text().strip()
assert e['tests']==q['expected_cases']>0, (q['expected_cases'],e)
assert e['tests']==sum(e[k] for k in ['pass','fail','skipped','cancelled','todo']),e
assert not(e['skipped'] or e['cancelled'] or e['todo']),e
assert q['runner_exit']==(1 if e['fail'] else 0)
for a,m in [('lines',r),('branches',r),('js-function',j),('js-block',j)]:
    assert focus or m.get(a+'_total',0)>0,(a,m)
    assert m.get(a+'_total',0)==sum(m.get(a+x,0) for x in ['_hit','_panic','_blind']),(a,m)
assert focus or (q['v8_files']>0 and q['rust_files']>0)
assert j.get('js-block_total_utf16',0)==sum(j.get('js-block_'+s+'_utf16',0) for s in ('hit','panic','blind'))
keys=['metric','path','start_line','start_col','end_line','end_col','direction_or_function']
def rows(path):
    with path.open() as f:
        return list(csv.DictReader(f,delimiter='\t'))
def key(row):return tuple(row[k] for k in keys)
main=rows(p/'blindspots.tsv');strict=rows(p/'blindspots-unreachable-only.tsv');exc=rows(p/'panic-exclusions.tsv')
mainkeys={key(row) for row in main}; strictkeys={key(row) for row in strict}; exckeys={key(row) for row in exc}
assert len(mainkeys)==len(main) and len(strictkeys)==len(strict) and len(exckeys)==len(exc)
assert strictkeys==mainkeys|{key(row) for row in exc if row['panic_kind']!='UNREACHABLE'}
assert not (mainkeys&exckeys)
for src,target in [('blindspots.tsv','盲点账本.tsv'),('blindspots-unreachable-only.tsv','盲点账本-仅排不可达.tsv'),('panic-exclusions.tsv','主动Panic排除.tsv')]:
    shutil.copyfile(p/src,p/target)
metrics=[('Rust 源码行','rust-line','lines',r),('Rust 分支方向','rust-branch','branches',r),
         ('Node/V8 函数','js-function','js-function',j),('Node/V8 无重叠区间','js-block','js-block',j)]
assert Counter(x['metric'] for x in main)==Counter({k:m.get(prefix+'_blind',0) for _,k,prefix,m in metrics})
assert Counter(x['metric'] for x in strict)==Counter({k:m.get(prefix+'_blind',0)+q['strict_extra'].get(k,0) for _,k,prefix,m in metrics})
tbl=[]
for label,k,prefix,m in metrics:
    total,hit,panic,blind=(m.get(prefix+s,0) for s in ['_total','_hit','_panic','_blind'])
    if not total and focus:
        tbl.append(f'| {label} | 未测量 | — | — | — | — |')
        continue
    tbl.append(f'| {label} | {total} | {hit} | {panic} | {blind} | {blind+q["strict_extra"].get(k,0)} |')
ptbl=[]
for kind in ('UNREACHABLE','NOT_SUPPORT','CAPACITY','UNEXPECTED'):
    items=q['panic_exclusions'].get(kind,{})
    ptbl.append(f'| {kind} | {q["panic_inventory"].get(kind,0)} | '+ ' | '.join(str(items.get(k,0)) for _,k,_,_ in metrics)+' |')
audit=Counter(row['status'] for row in rows(p/'panic-anchor-audit.tsv'))
scope=f'定向用例 `{focus}`。账本用于检查改动触达。全量覆盖门禁需运行完整用例集合。' if focus else '全量回归。'
worktree='附带工作区变更 `source.diff`。' if (p/'source.diff').stat().st_size else ''
s=f"""# 正式 E2E 盲点账本

工作基线 `{q['baseline']}`。{worktree}{scope}本轮共运行 {e['tests']} 例：{e['pass']} 通过、{e['fail']} 失败、0 跳过/取消/待办。失败例的实际触达仍计入。

| 口径 | 已测总单位 | 已触达 | 精确终止排除 | 正式未触达 | 仅排不可达时未触达 |
|---|---:|---:|---:|---:|---:|\n{chr(10).join(tbl)}

| 终止类型 | 断点账本站点 | 排除 Rust 行 | 排除 Rust 方向 | 排除 V8 函数 | 排除 V8 区间 |
|---|---:|---:|---:|---:|---:|\n{chr(10).join(ptbl)}

- 正式口径只排账本已治理、源坐标匹配且证据可切下的终止部分。四类 Panic 均可排除，但分支方向只排完整分支体直接进入已治理 Panic 的方向；条件子表达式、正常分支及混有其他可执行工作的位置仍要求验收。两种终止口径共用同一次 E2E，保留 `panic-obligations.tsv`。
- 账本锚点对齐仅接受 Git 上未改写的精确源行及同类别 AST 位置，不猜测近邻。复核：{dict(audit)}；拒配点不排除，见 `panic-anchor-audit.tsv`。
- V8 新单位是函数内部去重、切分的实际未触达区间，而不是历史原始混合块。各次 V8 精确执行范围取并集，以更深层零块抵销该次父范围；切完再除精确终止，保留混合区间实际未达部分。函数与区间不相加，旧块数与新区间数不是同单位。
- V8 实测 {j.get('js-block_total_utf16',0)} 个 UTF-16 源码单位；触达 {j.get('js-block_hit_utf16',0)}，精确排除 {j.get('js-block_panic_utf16',0)}，未达 {j.get('js-block_blind_utf16',0)}。另有 {j.get('js-block_lexical_residue',0)} 个纯空白／大括号／空语句残片仅作测量记录、不计盲点（`v8-lexical-residues.tsv`）。原区间和新归一化定位见 `v8-normalization.tsv`。
- Rust 物理行用 LLVM LCOV DA；逻辑方向按含文件的精确范围和 true/false 合并。第三方、Shell、未映射/未加载代码不冒充命中或零命中，见 `not-in-measurement.tsv`。
"""
(p/'盲点账本.md').write_text(s)
print(s)
