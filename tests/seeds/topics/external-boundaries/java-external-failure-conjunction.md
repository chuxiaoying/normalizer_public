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

条件调用失败才执行后续端口时，继续条件必须保护尚未发生的回执。例如先调用 `first(id)`；只有它返回 false 才调用可能抛 `NErr` 的 `second(id)`；只有第二次调用抛出该异常才调用 `third(id)`。第二次调用无论正常返回 true 或 false 都不调用第三次，且自身调用仍保留在 S。令 `C = CASE WHEN $e_0 THEN false ELSE completion.is_throw($e_1, NErr) END`，第三次调用的条件为 C，返回为 `CASE WHEN C THEN $e_2 ELSE false END`。异常被捕获，不在入口的 `throws` 中出现；第一次调用为 true 时不观察第二次回执。按 CF-03 消去多余的同值 CASE，不改变回执取得范围。

若上例第二个端口还可能抛 `OtherErr`，且只捕获 `NErr`，则只有 `NErr` 才继续调用第三个端口；`OtherErr` 向入口外传播。不能把“不是 `NErr`”当作成功：它还包括 `OtherErr`。两种异常条件都先受第一次调用结果保护，第一次为 true 时不能读取未发生的第二次回执。

**只接住两种失败中的一种。** 四次端口调用依次放在终态 try/catch 中；前次指定失败才进入下一层，任何正常回执都返回 false。第二端口声明 `SecondError` 和 `OtherError`，只捕获前者；后者传播到入口。第四次调用只在前面依次发生 `FirstError`、`SecondError`、`ThirdError` 时执行。其条件按首命中先排除第一次正常完成；第二臂只在第二次抛 `SecondError` 时读取第三次失败判断，其余路径返回 false。原来嵌套的条件可展开为三臂 CASE，比嵌套四臂更小（MA-04、CF-03）；不能把第二次非 `SecondError` 的路径偷换成正常完成，因为它还包含 `OtherError`。正常 R 恒为 false，但所有实际调用及未捕获异常仍保留。

**同一次回执的失败标志与成功值互斥。** `value`、`failed` 都从 false 开始；只在 enabled 时调用端口，成功把布尔回执存进 value，失败只把 failed 设为 true。返回 `failed && value` 恒为 false：未调用或成功时 failed 为 false，失败时 value 仍为 false。调用仍按 enabled 保留在 S，已捕获的失败不进入 throws；不能因为 R 为常量删除调用，也不能把同一回执的互斥条件留作可达返回路径。

**从失败后的对象类型恢复同一次完成条件。** 三次端口调用依次只在前次失败时发生。每次调用前保留 Ready 对象，捕获该次失败后改用 Failed 对象，随后用 `instanceof Failed` 判断；对象只在本次调用内使用，不增加 E 或 S。第三次未调用或正常完成时返回 false，只有三次都失败才返回 true。按 SE-01 执行对象创建、别名赋值和类型判断，按 PERS-07 保持回执取得域。完整 R 的最小首命中链依次排除第一次正常、第二次正常，再读取第三次失败；同一正常前缀不能重复。第三次调用的条件先排除第一次正常，再检查第二次失败，不在 ELSE 重复已经成立的第一次失败。各调用的布尔成功值不影响上述规则，实际调用仍按次序保留。
