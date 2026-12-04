# 集合容器

**测试意图分类**　内核-集合类型-集合容器

数组依次保存 2 和 7，读取十位与个位得到 27；每项按自己的位置参与运算。

## 输入原始代码

```java
class CanonicalArray {
    static int digits() {
        int[] values = {2, 7};
        return values[0] * 10 + values[1];
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalArray.java#CanonicalArray.digits, returns: number }
P: { parameters: {} }
R: '27'
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-constant-array/CanonicalArray.digits/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
