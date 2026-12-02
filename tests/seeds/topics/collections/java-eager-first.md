# Hello World：先完整取号，再返回第一项

## 设计意图

对比先完整投影后取第一项与惰性取首项。后续行为空也可在投影中先失败；集合全空时是索引异常，不能见到索引零就跳过其他行。

[本主题](README.md)

## 输入原始代码

rows 可以是空数组。数组及其中每一行都不是 null，按数组顺序读取时，行内的 ticket 可以是 null。

```java
class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids = new int[rows.length];
        for (int i = 0; i < rows.length; i++) ids[i] = rows[i].ticket.id;
        return ids[0];
    }
}
```

## AI 预处理结果

在 `Row.ticket` 上用 `@N.Nullable` 声明该字段可空。局部有序投影替换 ids 的分配和填充，依次读取每一行的 ticket.id，遇到空引用立即抛出 NPE，成功时 ids 为完整的有序数列。保留原 return。数组资源耗尽在本例观察范围之外。

```diff
--- a/src/Batch.java
+++ b/src/Batch.java
@@ -1,9 +1,13 @@
+import normalizer.intrinsics.N;
+
 class Ticket { int id; }
-class Row { Ticket ticket; }
+class Row { @N.Nullable Ticket ticket; }
 class Batch {
     static int firstId(Row[] rows) {
-        int[] ids = new int[rows.length];
-        for (int i = 0; i < rows.length; i++) ids[i] = rows[i].ticket.id;
+        int[] ids;
+        /* @normalizer-ir
+           ids = from rows as row yield row.ticket.id
+        */
         return ids[0];
     }
 }
```

## 归一化最终结果

```yaml
schema: normalizer.pers/1

types:
  Ticket: { fields: { id: number } }
  Row: { fields: { ticket: 'Ticket?' } }
entry: { function: src/Batch.java#Batch.firstId, returns: number }
P:
  parameters:
    rows: { position: 0, type: 'Row[]' }
R: FIRST(r.ticket.id FROM rows AS r)
throws:
  - { type: java.lang.ArrayIndexOutOfBoundsException, when: '0 == LENGTH(rows)' }
  - { type: java.lang.NullPointerException, when: '0 < COALESCE(SUM(SELECT 1 FROM rows AS r WHERE r.ticket IS NULL), 0)' }
```

完整取号先完成，成功后才取索引。这里的 FIRST 只是正常结果的显示，不能移除全数组的缺失检查。空输入已蕴含没有缺失行，故其越界条件无需再写一条否定检查。

**判别例**　首行 id 为 21、第二行 ticket 为空时必须抛 NPE；只有首行时返回 21；空数组在最终索引处越界。

局部 `Row[] same = rows` 只绑定同一个已取得的数组；随后通过 `same` 做完整投影，P、R、异常条件仍指向原来的 `rows`，不新增参数、读取或副作用。别名的组件声明仍是同一个 `Row`，不能只凭内部容器形状推断。

本例目标为 `int[]`。只把 `ticket.id` 改成字符串而不改变目标时，投影和目标类型不相容，按静态校验拒绝；不能因为某项最终没被返回而忽略类型冲突。这不是说所有投影都只能产生整数。

**负下标也得等投影完成。** 把最后一行改为 `return ids[-1];`，输入及投影不变。若任一行的 ticket 为空，先抛 NPE；其余输入（包括空数组）才在下标处抛 `ArrayIndexOutOfBoundsException`。全部路径都失败，没有 R。若输入合同进一步保证 ticket 非空，并不捕获下标异常，那么 `return ids[1 - 3];` 的所有路径都抛下标异常：引擎先取得实际下标值，不把这段普通算术从交接的 IR 里抹掉。

**捕获下标越界不捕获前序的投影异常。** 若用 `try { return ids[-1]; } catch (ArrayIndexOutOfBoundsException e) { return -1; }` 替换最后一行，先完整投影的次序不变。没有 ticket 缺失时下标异常被捕获，R 是 `-1`；有缺失时投影先抛 NPE，不进入该 try。R 不能再含一个以投影失败为条件的 null 分支。

同一个 try 即使再写一条 `catch (NullPointerException e)`，也接不到在 try 之前已经发生的 NPE。若再加参数 `selected`，在投影结束后仅当它为真才进入 try，正常域为 `CASE WHEN selected THEN -1 ELSE 7 END`（未选择时返回 7）；投影失败仍不取该结果。若该 try 的 finally 在 `replace` 为真时返回 8，则正常域为 `CASE WHEN replace THEN 8 ELSE -1 END`；finally 同样不会因更早的投影失败而凭空执行。

**提前抛出不恢复到已取得的投影守卫。** 在投影前先取得 `blocked = (primary && blockedPrimary) || (!primary && blockedBackup)`，随后按 `primary` 选择两套校验：主策略只在 `blockedPrimary` 为真时抛出 `IllegalArgumentException`，备选策略只在 `blockedBackup` 为真时抛出同类异常。只在 `blocked` 为真时做完整投影并读第一项，否则返回 -1。真值在抛出之前已取得，但它为真的每一路均已因选中策略而终止，不能再读行或下标。因此拒绝域只保留 `blockedPrimary AND primary OR blockedBackup AND NOT (primary)` 的原异常，其余路径返回 -1；即使 rows 为空或包含空 ticket，也不产生投影的空引用或越界异常。依据：[按源码执行](../../../../design/chapters/01-符号执行.md#se-01-按源码执行并维护真实状态)和[共同后续才坍缩](../../../../design/chapters/02-多重宇宙.md#mv-02-共同后续才坍缩)。

**下标来自调用方时，仍在取完整投影之后检查边界。** 增加 `int offset` 入参并返回 `ids[offset]`，正常结果是 `(SELECT r.ticket.id FROM rows AS r)[offset]`。只有投影成功后，`offset < 0 OR offset >= LENGTH(rows)` 才产生越界；可空 ticket 导致的前序 NPE 不归到越界。交给局部 `index = offset` 也不会换掉已取得的下标。普通的下标算式仍由内核求值，例如 `1 + 2` 索引的是原顺序里第四项。

`ids.length` 恰等于成功投影的原数组长度，既不去重也不跳过行；返回长度也不能省略整批投影的空值检查。若每行 ticket 明确非空，先在源码中用 `offset < 0 || offset >= ids.length` 返回 25，再读下标，就不再有越界路径。反过来，仅在 `offset >= 0 && offset < ids.length` 时读取，否则返回 25，同样定形为 `CASE WHEN offset > -1 AND offset < LENGTH(rows) THEN (SELECT r.ticket.id FROM rows AS r)[offset] ELSE 25 END`。

**整数区间使用同一份已物化长度。** 对已投影的 ids，`count from [0, length(ids))` 与直接读 `ids.length` 相同。只换局部别名或把同一长度取两次 min，不增加观察。若区间是 `[1, length(ids))`，或者等价地从零数到 `length(ids) - 1`，空和单项数组都得 0，其余才得 `LENGTH(rows) - 1`，所以两个写法定为 `CASE WHEN 2 > LENGTH(rows) THEN 0 ELSE LENGTH(rows) - 1 END`。分量可空产生的前序 NPE 继续独立保留。

**已物化序列可以按实证安全的位置再读取。** `sum from [0, length(ids)) as i yield ids[i]` 对已取得的全部值求和。每一原始行恰贡献自己的 `ticket.id`；按 `length(ids) - 1 - i` 倒序穷尽同一批位置时，精确整数和不变。这两种和值都可定为 `COALESCE(SUM(SELECT r.ticket.id FROM rows AS r), 0)`，不会省掉更早物化时的空引用异常。若筛选的是该位置的取得值，比如 `ids[i] > 0`，可一起换回原行字段；若条件是 `i > 0`，它本身看位置，就不能丢掉位置关系。按正序或逆序取 `first` 也保留实际的顺序，两者不合并。若用 `i + 1` 读完整长度且没有缩小上界，无法证明最后一次索引合法，应报告不满足关系交付合同，不产生部分结果。
