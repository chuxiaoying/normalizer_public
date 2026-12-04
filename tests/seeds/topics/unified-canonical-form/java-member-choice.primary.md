# choose · 成员任选

**测试意图分类**　内核-集合类型-关系代数-choose · 成员任选

从同一数组独立任选两次再相加；对 [2, 7] 允许 4、9、14，空数组两次使用 backup。

## 输入原始代码

```java
import java.util.Arrays;

class CanonicalPick {
    static int total(int[] values, int backup) {
        int first = Arrays.stream(values).unordered().findAny().orElse(backup);
        int second = Arrays.stream(values).unordered().findAny().orElse(backup);
        return first + second;
    }
}
```

## 分析副本

应用以下替换，其余源码原样交付。

```diff
--- a/src/CanonicalPick.java
+++ b/src/CanonicalPick.java
@@ -1,9 +1,9 @@
-import java.util.Arrays;
-
 class CanonicalPick {
     static int total(int[] values, int backup) {
-        int first = Arrays.stream(values).unordered().findAny().orElse(backup);
-        int second = Arrays.stream(values).unordered().findAny().orElse(backup);
+        int first;
+        /* @normalizer-ir first = choose from values else backup */
+        int second;
+        /* @normalizer-ir second = choose from values else backup */
         return first + second;
     }
 }
```

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalPick.java#CanonicalPick.total, returns: number }
P:
  parameters:
    values: { position: 0, type: 'number[]' }
    backup: { position: 1, type: number }
R: |-
  CHOOSE(values DEFAULT backup AS member0 YIELD
    CHOOSE(values DEFAULT backup AS member1 YIELD member0 + member1))
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-member-choice/CanonicalPick.total/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
