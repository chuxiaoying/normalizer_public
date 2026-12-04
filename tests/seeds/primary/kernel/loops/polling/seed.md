# 外部轮询的终止条件

**测试意图分类**　内核-循环-外部轮询的终止条件

就绪状态每次由外部重新回答。没有等待次数上限或完成约定时，无法给出这次调用的完整结果。

## 原程序

```java
class ReadinessService {
    private final ReadinessClient readinessClient;

    ReadinessService(ReadinessClient readinessClient) {
        this.readinessClient = readinessClient;
    }

    int readWhenReady(int accountId) {
        while (!readinessClient.isReady(accountId)) {
            readinessClient.waitForChange(accountId);
        }
        return readinessClient.readScore(accountId);
    }

    int recursiveNormalize(int value) {
        if (value <= 0) {
            return 0;
        }
        return recursiveNormalize(value - 1) + 1;
    }
}

interface ReadinessClient {
    boolean isReady(int accountId);
    void waitForChange(int accountId);
    int readScore(int accountId);
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/loops-and-termination/java-loop-unknown.md)。本主例选取的正式入口是 `src/ReadinessService.java#ReadinessService.INSTANCE.readWhenReady`。

[ReadinessService.java](original/src/ReadinessService.java)

## 预期拒绝

```yaml
fragments:
  - "[NORM-EXTERNAL-POLL]"
  - kind=PREPROCESS_REQUIRED
  - external response
  - no finite bound
kind: PREPROCESS_REQUIRED
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
