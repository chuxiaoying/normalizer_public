# sum · 逐项求和

**测试意图分类**　内核-集合类型-关系代数-sum · 逐项求和

分别给 left 和 right 的每项加 initial，再用左和减右和；两个 SUM 各自引用自己的来源。

## 输入原始代码

```java
class CanonicalFolds {
    static int difference(int[] left, int[] right, int initial) {
        int leftValue = 0;
        for (int leftItem : left) {
            leftValue += leftItem + initial;
        }
        int rightValue = 0;
        for (int rightItem : right) {
            rightValue += rightItem + initial;
        }
        return leftValue - rightValue;
    }
}
```

## 分析副本

应用以下替换，其余源码原样交付。

```diff
--- a/src/CanonicalFolds.java
+++ b/src/CanonicalFolds.java
@@ -1,13 +1,13 @@
 class CanonicalFolds {
     static int difference(int[] left, int[] right, int initial) {
-        int leftValue = 0;
-        for (int leftItem : left) {
-            leftValue += leftItem + initial;
-        }
-        int rightValue = 0;
-        for (int rightItem : right) {
-            rightValue += rightItem + initial;
-        }
+        int leftValue;
+        /* @normalizer-ir
+           leftValue = sum from left as leftItem yield leftItem + initial
+        */
+        int rightValue;
+        /* @normalizer-ir
+           rightValue = sum from right as rightItem yield rightItem + initial
+        */
         return leftValue - rightValue;
     }
 }
```

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalFolds.java#CanonicalFolds.difference, returns: number }
P:
  parameters:
    left: { position: 0, type: 'number[]' }
    right: { position: 1, type: 'number[]' }
    initial: { position: 2, type: number }
R: |-
  COALESCE(SUM(SELECT value + initial FROM left), 0) - COALESCE(SUM(SELECT value + initial FROM right), 0)
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-pure-fold-definitions/CanonicalFolds.difference/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
