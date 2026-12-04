# 可达调用缺少实现

**测试意图分类**　内核-环境观察与外部调用-可达调用缺少实现

入口真的走到一个只有 native 声明的方法时，应指出缺失的目标并停止交付。

## 原程序

```java
class UnsupportedBoundary {
    static String format(int value) {
        return runtimeFormat(value);
    }

    static native String runtimeFormat(int value);
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-unsupported-source-boundary.md)。本主例选取的正式入口是 `src/UnsupportedBoundary.java#UnsupportedBoundary.format`。

[UnsupportedBoundary.java](original/src/UnsupportedBoundary.java)

## 预期拒绝

```yaml
fragments:
  - "[NORM-OUT-OF-SOURCE]"
  - kind=ABORT
  - UnsupportedBoundary.runtimeFormat
  - not-support
kind: ABORT
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
