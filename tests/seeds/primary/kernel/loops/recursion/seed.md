# 递归的终止依据

**测试意图分类**　内核-循环-递归的终止依据

正数路径用原值再次进入同一方法；有一个基例仍不足以证明这条路径会结束。

## 原程序

```java
class Recursive {
    static int down(int value) {
        if (value <= 0) return 0;
        return down(value) + 1;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/loops-and-termination/java-recursive.md)。本主例选取的正式入口是 `src/Recursive.java#Recursive.down`。

[Recursive.java](original/src/Recursive.java)

## 预期拒绝

```yaml
fragments:
  - "[NORM-RECURSION]"
  - kind=PREPROCESS_REQUIRED
  - Recursive.down
kind: PREPROCESS_REQUIRED
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
