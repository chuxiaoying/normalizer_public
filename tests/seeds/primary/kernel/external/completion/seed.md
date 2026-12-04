# 外部调用的成功与失败

**测试意图分类**　内核-环境观察与外部调用-外部调用的成功与失败

查询成功就返回这次的评分，只有声明的不可用异常被捕获时才返回零。

## 原程序

```java
class RiskService {
    private final RiskClient riskClient;

    RiskService(RiskClient riskClient) {
        this.riskClient = riskClient;
    }

    int riskScore(int accountId) {
        try {
            return riskClient.fetchScore(accountId);
        } catch (RiskUnavailable ignored) {
            return 0;
        }
    }
}

interface RiskClient {
    int fetchScore(int accountId) throws RiskUnavailable;
}

class RiskUnavailable extends RuntimeException {}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/external-boundaries/java-external-scalar.md)。本主例选取的正式入口是 `src/RiskService.java#Beans.ENTRY.riskScore`。

[RiskService.java](original/src/RiskService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/RiskService.java#Beans.ENTRY.riskScore
  returns: number
P:
  parameters:
    accountId:
      position: 0
      type: number
S:
  - call:
      external: src/RiskService.java#Beans.ENTRY.riskClient.fetchScore
      args:
        - accountId
      returns: number
      result: $e_0
R: |-
  CASE
    WHEN completion.is_return($e_0) THEN $e_0
    ELSE 0
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
