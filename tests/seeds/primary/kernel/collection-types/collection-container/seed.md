# 集合容器

**测试意图分类**　内核-集合类型-集合容器

按顺序存入的两个数可以按下标取回，分别参与十位和个位的计算。

## 输入原始代码

```java
class CanonicalArray {
    static int digits() {
        int[] values = {2, 7};
        return values[0] * 10 + values[1];
    }
}
```

## 预处理结果

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalArray.java#CanonicalArray.digits, returns: number }
P: { parameters: {} }
R: '27'
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
