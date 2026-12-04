# 终态异常载荷排序

**测试意图分类**　内核-统一定形-终态异常载荷排序

三个互斥编号抛同类型异常：分别无消息、带 alpha 或 zeta。终态展示顺序由载荷确定，每项保留自己的触发条件。

## 输入原始代码

```java
class CanonicalFailure {
    static int validate(int code) {
        if (code == 2) throw new RuntimeException("zeta");
        if (code == 1) throw new RuntimeException("alpha");
        if (code == 3) throw new RuntimeException();
        return code;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalFailure.java#CanonicalFailure.validate, returns: number }
P: { parameters: { code: { position: 0, type: number } } }
R: code
throws:
  - { type: java.lang.RuntimeException, when: 'code == 3' }
  - { type: java.lang.RuntimeException, when: 'code == 1', payload: '"alpha"' }
  - { type: java.lang.RuntimeException, when: 'code == 2', payload: '"zeta"' }
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-exception-payload/CanonicalFailure.validate/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
