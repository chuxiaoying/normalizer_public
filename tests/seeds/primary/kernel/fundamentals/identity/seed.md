# 对象身份

**测试意图分类**　内核-基础-对象身份

两个对象字段可以一样，引用仍可能不同；身份判断回答它们是否指向同一对象。

## 原程序

```java
class Box {
    int value;
}

class Identity {
    static boolean sameValue(Box left, Box right) {
        return left.value == right.value;
    }

    static boolean sameIdentity(Box left, Box right) {
        return left == right;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/objects-and-types/java-structural-vs-identity.md)。本主例选取的正式入口是 `src/Identity.java#Identity.sameIdentity`。

[Identity.java](original/src/Identity.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  Box:
    fields:
      value: number
entry:
  function: src/Identity.java#Identity.sameIdentity
  returns: bool
P:
  parameters:
    left:
      position: 0
      type: Box
    right:
      position: 1
      type: Box
R: left == right
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
