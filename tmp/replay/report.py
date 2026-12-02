import csv,json,shutil,sys
from pathlib import Path
p=Path(sys.argv[1]); q=json.loads((p/'summary.json').read_text()); e=q['e2e']; r=q['rust']; j=q['v8']
assert q['baseline']=='7547444fbc50b9be8a40b26e14b4ea8d2b29cbf8'
assert e['tests']==4238 and e['tests']==sum(e[k] for k in ['pass','fail','skipped','cancelled','todo']),e
assert not(e['skipped'] or e['cancelled'] or e['todo']),e
assert q['runner_exit']==(1 if e['fail'] else 0)
for a,m in [('lines',r),('branches',r),('js-function',j),('js-block',j)]:
    assert m[a+'_total']==sum(m.get(a+x,0) for x in ['_hit','_panic','_blind']),(a,m)
assert q['v8_files']>0
for src,target in [('blindspots.tsv','盲点账本.tsv'),('panic-exclusions.tsv','主动Panic排除.tsv')]:shutil.copyfile(p/src,p/target)
observed=[e['tests'],e['pass'],e['fail'],r['lines_blind'],r['branches_blind'],j['js-function_blind'],j['js-block_blind']]
expected=[4238,3713,525,501,352,13,493]
status=('与上次汇总一致。' if observed==expected else f'与上次汇总不全一致：新 {observed}，旧 {expected}；以此次证据为准，不将新账称为逐项恢复的历史原件。')
keys=['metric','path','start_line','start_col','end_line','end_col','direction_or_function']
with (p/'盲点账本.tsv').open() as f:
    rows=list(csv.DictReader(f,delimiter='\t'))
assert len(rows)==len({tuple(row[k] for k in keys) for row in rows})==sum(observed[3:])
with (p/'not-in-measurement.tsv').open() as f:
    unmapped=list(csv.DictReader(f,delimiter='\t'))
def row(name,kind,data):
    return '| '+name+' | '+' | '.join(str(data.get(kind+k,0)) for k in ('_total','_hit','_panic','_blind'))+' |'
tbl='\n'.join(row(label,key,data) for label,key,data in [('Rust 源码行','lines',r),('Rust 分支方向','branches',r),('Node/V8 函数','js-function',j),('Node/V8 块区间','js-block',j)])
s=f"""# E2E 盲点账本（冻结基线复采）

基线：`{q['baseline']}`。独立 worktree 按原计量算法重跑正式命令 `implementation/tools/normalizer test business-examples`；未把 Rust 单测、架构测试或第三方依赖算进命中。复采并非从云盘找回已丢失的历史原件。

本轮 {e['tests']} 例，{e['pass']} 通过、{e['fail']} 失败，跳过、取消、待办均为零。失败例观测到的触达仍计入。{status}

| 口径 | 原始测得 | 触达 | 排除主动不变量终止 | 未触达 |
|---|---:|---:|---:|---:|
{tbl}

- Rust 行来自 Rust 1.90.0 的 LLVM LCOV 物理映射 `DA`；分支按 JSON 中精确文件起止坐标及真假方向聚合。同一源位置的泛型/展开实例只算一个，任一实例触达即触达。
- V8 记录正常执行过程中加载的项目工具 JS，不记录第三方或实际用户业务程序。函数和块分别统计；在透明合并覆盖范围前保留逐进程证据。
- 只有可精确映射到主动不变量终止的 Rust `unreachable!`/`panic!` 或 JS 明示 `invariant:` 的 throw 才排除。受控容量及业务拒绝不按 Panic 豁免。不能把邻接正常路径当作已排除。
- 未映射 Rust 文件或未加载前端代码另见 `not-in-measurement.tsv`（共 {len(unmapped)} 条），不冒充零命中；Shell 不在 Rust/Node 测量范围内。
- `盲点账本.tsv` 已逐项校验唯一键；`主动Panic排除.tsv` 给出排除坐标。
"""
(p/'盲点账本.md').write_text(s)
print(s)
