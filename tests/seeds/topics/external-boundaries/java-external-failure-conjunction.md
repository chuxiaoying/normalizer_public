# 外部端口的失败合取

## 设计意图

检验三个外部端口的布尔结果以合取方式组合时的归一化：每个调用的回执都带"完成才可用"的守卫，合取的短路顺序决定后续调用在什么条件下才发生。

## 输入原始代码

```java
import normalizer.intrinsics.N;
class NErr extends RuntimeException {}
class Ports { native boolean ok(int id) throws NErr; native boolean ok2(int id) throws NErr; native boolean ok3(int id) throws NErr; }
class Nest {
    static final Nest INSTANCE = new Nest(new Ports());
    @N.External private final Ports client;
    Nest(Ports client) { this.client = client; }
    boolean run(int id) {
        return (client.ok(id) && client.ok2(id)) && client.ok3(id);
    }
}
```

## AI 预处理结果

**原样通过。** 三个 native 声明、一个 external 字段与一次布尔合取都由原生语法表达。

## 归一化最终结果

```yaml
P:
  parameters:
    id:
      position: 0
      type: number
R: |-
  CASE
    WHEN CASE
      WHEN $e_0 THEN $e_1
      ELSE false
    END THEN $e_2
    ELSE false
  END
S:
- call:
    args:
    - id
    external: src/Nest.java#Nest.INSTANCE.client.ok
    result: $e_0
    returns: bool
- call:
    args:
    - id
    external: src/Nest.java#Nest.INSTANCE.client.ok2
    result: $e_1
    returns: bool
    when: |-
      CASE
        WHEN completion.is_return($e_0) THEN $e_0
        ELSE false
      END
- call:
    args:
    - id
    external: src/Nest.java#Nest.INSTANCE.client.ok3
    result: $e_2
    returns: bool
    when: |-
      CASE
        WHEN CASE
          WHEN CASE
            WHEN completion.is_return($e_0) THEN $e_0
            ELSE false
          END THEN completion.is_throw($e_1, NErr)
          ELSE true
        END THEN false
        ELSE $e_1
      END
entry:
  function: src/Nest.java#Nest.INSTANCE.run
  returns: bool
schema: normalizer.pers/1
throws:
- type: NErr
  when: |-
    CASE
      WHEN CASE
        WHEN completion.is_return($e_0) THEN CASE
          WHEN $e_0 THEN completion.is_throw($e_1, NErr)
          ELSE false
        END
        ELSE true
      END THEN true
      ELSE CASE
        WHEN CASE
          WHEN $e_0 THEN $e_1
          ELSE false
        END THEN completion.is_throw($e_2, NErr)
        ELSE false
      END
    END
```
