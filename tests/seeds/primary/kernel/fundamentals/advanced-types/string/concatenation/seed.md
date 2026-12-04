# 文本拼接

**测试意图分类**　内核-基础-高级原生类型-字符串-文本拼接

依次拼接前缀和编号，结果中的字符顺序与源码一致。

## 输入原始代码

```java
class CanonicalLabel {
    static String label() {
        return "zone-" + "42";
    }
}
```

## 预处理结果

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalLabel.java#CanonicalLabel.label, returns: text }
P: { parameters: {} }
R: '"zone-42"'
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../../../seed-tree.yaml)
