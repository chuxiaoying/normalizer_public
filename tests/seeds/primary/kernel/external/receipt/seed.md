# 调用回执

**测试意图分类**　内核-环境观察与外部调用-调用回执

一次查询返回一份记录，读取标签时，字段类型来自端口声明，字段值来自这一次查询。

## 原程序

```java
class ExternalTypeDemo {
    private final Records port;
    ExternalTypeDemo(Records port) { this.port = port; }
    String label(int id) {
        Packet packet = port.lookup(id);
        return packet.label;
    }
}
interface Records { Packet lookup(int id); }
class Packet { boolean approved; String label; }
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/external-boundaries/java-external-declaration-types.md)。本主例选取的正式入口是 `src/ExternalTypeDemo.java#Beans.ENTRY.label`。

[ExternalTypeDemo.java](original/src/ExternalTypeDemo.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/ExternalTypeDemo.java#Beans.ENTRY.label
  returns: text
P:
  parameters:
    id:
      position: 0
      type: number
types:
  Packet:
    fields:
      approved: bool
      label: text
S:
  - call:
      external: src/ExternalTypeDemo.java#Beans.ENTRY.port.lookup
      args:
        - id
      result: $e_0
      returns: Packet
R: $e_0.label
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
