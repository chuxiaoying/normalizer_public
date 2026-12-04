# 有界重试

**测试意图分类**　内核-循环-有界重试

评分最多请求三次，哪次成功就用哪次的回执。三次都失败才进入积分兜底。

## 原程序

```java
class ScoreService {
    private final ScoreClient scoreClient;

    ScoreService(ScoreClient scoreClient) {
        this.scoreClient = scoreClient;
    }

    int fetchScore(int accountId, int availableCredits) {
        for (int attempt = 0; attempt < 3; attempt++) {
            try {
                return scoreClient.fetchScore(accountId);
            } catch (RetryableScoreError ignored) {
                // retry
            }
        }
        int fallbackScore = 0;
        for (int credit = 0; credit < availableCredits; credit++) {
            fallbackScore++;
        }
        return fallbackScore;
    }
}

interface ScoreClient {
    int fetchScore(int accountId) throws RetryableScoreError;
}

class RetryableScoreError extends RuntimeException {}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/loops-and-termination/java-loop-bounded-retry.md)。本主例选取的正式入口是 `src/ScoreService.java#ScoreService.INSTANCE.fetchScore`。

[ScoreService.java](original/src/ScoreService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/ScoreService.java#ScoreService.INSTANCE.fetchScore
  returns: number
P:
  parameters:
    accountId:
      position: 0
      type: number
    availableCredits:
      position: 1
      type: number
S:
  - call:
      external: src/ScoreService.java#ScoreService.INSTANCE.scoreClient.fetchScore
      args:
        - accountId
      returns: number
      result: $e_0
  - call:
      external: src/ScoreService.java#ScoreService.INSTANCE.scoreClient.fetchScore
      args:
        - accountId
      returns: number
      result: $e_1
      when: completion.is_throw($e_0, RetryableScoreError)
  - call:
      external: src/ScoreService.java#ScoreService.INSTANCE.scoreClient.fetchScore
      args:
        - accountId
      returns: number
      result: $e_2
      when: |-
        CASE
          WHEN completion.is_return($e_0) THEN false
          ELSE completion.is_throw($e_1, RetryableScoreError)
        END
R: |-
  CASE
    WHEN completion.is_return($e_0) THEN $e_0
    WHEN completion.is_return($e_1) THEN $e_1
    WHEN completion.is_return($e_2) THEN $e_2
    WHEN availableCredits > 0 THEN availableCredits
    ELSE 0
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
