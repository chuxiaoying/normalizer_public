# 调用当时的请求值

**测试意图分类**　内核-环境观察与外部调用-调用当时的请求值

同一对象先后提交两次，中途通过别名改数量。每次请求都应保留提交当时的字段值。

## 原程序

```java
import normalizer.intrinsics.N;

class Draft {
    int sku;
    int units;
}

class Dispatch {
    @N.External
    private final Broker broker;

    Dispatch(Broker broker) {
        this.broker = broker;
    }

    void submit(Draft request) {
        broker.send(request.sku, request.units);
    }

    int send(int sku, int units, int revisedUnits) {
        Draft draft = new Draft();
        draft.sku = sku;
        draft.units = units;
        Draft alias = draft;
        submit(draft);
        alias.units = revisedUnits;
        submit(draft);
        return draft.units;
    }
}

class Broker {
    native void send(int sku, int units);
}

class Beans {
    static final Dispatch ENTRY = new Dispatch(new Broker());
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/external-boundaries/java-external-request-snapshot.md)。本主例选取的正式入口是 `src/Dispatch.java#Beans.ENTRY.send`。

[Dispatch.java](original/src/Dispatch.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Dispatch.java#Beans.ENTRY.send
  returns: number
P:
  parameters:
    sku:
      position: 0
      type: number
    units:
      position: 1
      type: number
    revisedUnits:
      position: 2
      type: number
S:
  - call:
      external: src/Dispatch.java#Beans.ENTRY.broker.send
      args:
        - sku
        - units
      returns: void
      result: $e_0
  - call:
      external: src/Dispatch.java#Beans.ENTRY.broker.send
      args:
        - sku
        - revisedUnits
      returns: void
      result: $e_1
R: revisedUnits
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
