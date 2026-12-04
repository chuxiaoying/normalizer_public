# 退出路径上的清理

**测试意图分类**　内核-异常与清理-退出路径上的清理

无论受保护的代码正常完成还是抛出，finally 都在入口最终完成前按源码执行。

## 原程序

```java
class RemoteError extends RuntimeException {}

class FinallyService {
    private final ScoreClient client;
    int attempts;

    FinallyService(ScoreClient client) { this.client = client; }

    int read(int accountId) {
        try {
            return client.fetch(accountId);
        } catch (RemoteError ignored) {
            return 0;
        } finally {
            attempts = attempts + 1;
        }
    }
}

interface ScoreClient {
    int fetch(int accountId) throws RemoteError;
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/control-flow/java-try-catch-finally.md)。本主例选取的正式入口是 `src/FinallyService.java#FinallyService.INSTANCE.read`。

[FinallyService.java](original/src/FinallyService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/FinallyService.java#FinallyService.INSTANCE.read
  returns: number
P:
  parameters:
    accountId:
      position: 0
      type: number
E:
  attempts:
    kind: state
    source: src/FinallyService.java#FinallyService.INSTANCE.attempts
    type: number
S:
  - call:
      external: src/FinallyService.java#FinallyService.INSTANCE.client.fetch
      args:
        - accountId
      returns: number
      result: $e_0
  - write:
      target: attempts
      value: attempts + 1
R: |-
  CASE
    WHEN completion.is_return($e_0) THEN $e_0
    ELSE 0
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
