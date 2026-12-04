# 条件分支归约

**测试意图分类**　内核-基础-条件分支归约

enabled 来自入口，真假均可达。真时返回 value，假时返回 value + 1，保留两臂和守卫。

## 输入原始代码

```java
class Unknown {
    static int choose(boolean enabled, int value) {
        return enabled ? value : value + 1;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/Unknown.java#Unknown.choose
  returns: number

P:
  parameters:
    enabled:
      position: 0
      type: bool
    value:
      position: 1
      type: number

R: CASE WHEN enabled THEN value ELSE value + 1 END
```

[正式主用例](../../../e2e/cases/topics/expression-simplification/expr-unknown-condition-preservation/Unknown.choose/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
