# 外部动作的先后

**测试意图分类**　内核-环境观察与外部调用-外部动作的先后

先登记再发送通知。两个调用都返回 void，仍要分别保留发生次序。

## 原程序

```java
class NotifyService {
    private final Notifier notifier;

    NotifyService(Notifier notifier) {
        this.notifier = notifier;
    }
    int send(int value) {
        notifier.register(value);
        notifier.accept(value);
        return value + 1;
    }
}
interface Notifier {
    void register(int value);
    void accept(int value);
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/external-boundaries/java-external-callback-order.md)。本主例选取的正式入口是 `src/NotifyService.java#Beans.ENTRY.send`。

[NotifyService.java](original/src/NotifyService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/NotifyService.java#Beans.ENTRY.send
  returns: number
P:
  parameters:
    value:
      position: 0
      type: number
S:
  - call:
      external: src/NotifyService.java#Beans.ENTRY.notifier.register
      args:
        - value
      returns: void
      result: $e_0
  - call:
      external: src/NotifyService.java#Beans.ENTRY.notifier.accept
      args:
        - value
      returns: void
      result: $e_1
R: value + 1
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
