# 状态与参数的来源

**测试意图分类**　内核-状态-状态与参数的来源

同名的额度一份由调用方传入，一份已存在于服务实例。计算差值时两份来源都要保留。

## 原程序

```java
class Quota {
    short units;
}

class QuotaService {
    Quota quota;

    int difference(Quota quota, short adjustment) {
        return quota.units - this.quota.units + adjustment;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-name-collision.md)。本主例选取的正式入口是 `src/QuotaService.java#QuotaService.INSTANCE.difference`。

[QuotaService.java](original/src/QuotaService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  Quota:
    fields:
      units: number
entry:
  function: src/QuotaService.java#QuotaService.INSTANCE.difference
  returns: number
P:
  parameters:
    quota:
      position: 0
      type: Quota
    adjustment:
      position: 1
      type: number
E:
  quota:
    kind: state
    source: src/QuotaService.java#QuotaService.INSTANCE.quota
    fields:
      units: number
R: adjustment + (P.quota.units - E.quota.units)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
