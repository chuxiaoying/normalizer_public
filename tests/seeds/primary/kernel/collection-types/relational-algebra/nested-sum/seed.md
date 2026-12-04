# 嵌套求和

**测试意图分类**　内核-集合类型-关系代数-嵌套求和

先在每个组内求和，再汇总各组结果，保留两层成员各自的归属。

## 原程序

```java
class NestedValues {
    static int total(int[][] groups) {
        int total;
        /* @normalizer-ir
           total = sum from groups as group
               yield sum from group as value yield value
        */
        return total;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../../topics/collections/java-nested.md)。本主例选取的正式入口是 `src/NestedValues.java#NestedValues.total`。

[NestedValues.java](original/src/NestedValues.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/NestedValues.java#NestedValues.total
  returns: number
P:
  parameters:
    groups:
      position: 0
      type: number[][]
R: COALESCE(SUM(SELECT COALESCE(SUM(SELECT value FROM grp AS value), 0) FROM groups AS grp), 0)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../../seed-tree.yaml)
