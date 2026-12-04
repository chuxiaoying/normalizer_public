# 含 CASE 子式的 LET 提取

**测试意图分类**　内核-统一定形-含 CASE 子式的 LET 提取

同一个含 CASE 的聚合在相同取得域内用于平方。共享整个聚合严格降低复杂度，返回式应只有一条 LET 定义。

## 输入原始代码

```java
class CaseReuse {
    static int square(int[] values, boolean enabled, int extra) {
        int offset = enabled ? extra : 0;
        int total = 0;
        for (int value : values) {
            total += value + offset;
        }
        return total * total;
    }
}
```

## 分析副本

应用以下替换，其余源码原样交付。

```diff
--- a/src/CaseReuse.java
+++ b/src/CaseReuse.java
@@ -1,10 +1,10 @@
 class CaseReuse {
     static int square(int[] values, boolean enabled, int extra) {
         int offset = enabled ? extra : 0;
-        int total = 0;
-        for (int value : values) {
-            total += value + offset;
-        }
+        int total;
+        /* @normalizer-ir
+           total = sum from values as value yield value + offset
+        */
         return total * total;
     }
 }
```

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CaseReuse.java#CaseReuse.square, returns: number }
P:
  parameters:
    values: { position: 0, type: 'number[]' }
    enabled: { position: 1, type: bool }
    extra: { position: 2, type: number }
R: |-
  LET $l_0 = COALESCE(SUM(SELECT value + CASE WHEN enabled THEN extra ELSE 0 END FROM values), 0)
  IN $l_0 * $l_0
```

[正式主用例](../../../e2e/cases/topics/expression-simplification/expr-case-when-let-extraction/CaseReuse.square/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
