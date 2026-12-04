# 字符串

**测试意图分类**　内核-基础-高级原生类型-字符串

依次拼接文本常量 "zone-" 与 "42"，返回 "zone-42"，保留前后缀次序。

## 输入原始代码

```java
class CanonicalLabel {
    static String label() {
        return "zone-" + "42";
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalLabel.java#CanonicalLabel.label, returns: text }
P: { parameters: {} }
R: '"zone-42"'
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-text-order/CanonicalLabel.label/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
