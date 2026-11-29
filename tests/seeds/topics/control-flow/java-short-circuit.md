# Hello World：短路布尔条件

## 设计意图

只有实际引用了条件回执的布尔式才需要这层保护。别处存在一个带守卫的 S，不改变与其无关的纯布尔式的规范形态。

检验左侧真假决定右侧是否真实求值。右侧包含有副作用或可能失败的操作时，短路必须保留；只有证明两侧已取得且总定义时，才可按纯布尔规则改写。短路 OR 的后续发布值或效果条件同样带取得域：已为真时不读取端口，另一分支才允许引用该次结果。后续调用的实参快照与是否执行是两种独立观察。

## 输入原始代码

只有激活状态且数值为正时入口才允许继续。

```java
class Guard {
    static boolean allowed(boolean active, int value) {
        return active && value > 0;
    }
}
```

## AI 预处理结果

**原样通过。** Java 的短路条件是原生控制表达，不为预处理改写。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Guard.java#Guard.allowed
  returns: bool

P:
  parameters:
    active:
      position: 0
      type: bool
    value:
      position: 1
      type: number

R: active AND value > 0
```

**预处理要点**：能由工程解析的短路表达式不需要 AI 改写，工程负责保持条件的业务组合关系。

**PERS 验收要点**：PERS 统一布尔语义，同时保留短路条件的逻辑依赖，不按语言分裂结果合同。

## 有外部观察的短路对照

如果 active 为 false，不应调用 probe；仅验收返回 false 无法区分“未调用”和“调用后仍返回 false”。本例端口约定正常返回数值。

```java
import normalizer.intrinsics.N;

class GuardWithProbe {
    static final GuardWithProbe INSTANCE = new GuardWithProbe(new Probe());

    @N.External
    private final Probe probe;

    GuardWithProbe(Probe probe) { this.probe = probe; }

    boolean allowed(boolean active, int value) {
        return active && probe.read(value) > 0;
    }
}

class Probe { native int read(int value); }
```

```yaml
schema: normalizer.pers/1
entry: { function: src/GuardWithProbe.java#GuardWithProbe.INSTANCE.allowed, returns: bool }
P:
  parameters:
    active: { position: 0, type: bool }
    value: { position: 1, type: number }
S:
  - call: { external: src/GuardWithProbe.java#GuardWithProbe.INSTANCE.probe.read, args: [value], returns: number, result: $e_0, when: active }
R: CASE WHEN active THEN $e_0 > 0 ELSE false END
```

派生对照先主动调用再判断，故 active 为 false 时两者都返回 false，但只有对照会调用端口。

另一条等价对照写成 `!(!active || probe.read(value) <= 0)`。未激活时不读取端口；激活时只调用一次，返回值和调用取得域都与原例一样。

## Java 的 `&`、`|`、`^` 在布尔输入上不短路

```java
import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(int cut) {
        return false & (N.currentTimeMillis() > cut);
    }
}
```

**原样通过。** 这不是 `&&`。两边都是布尔值时，Java 先取得左侧，再取得右侧；这里 R 可以化成 false，但 E 仍记录实取的时钟。反过来 `true | condition` 也会取得右侧。异或是在两边已取得后比较是否不同。若左侧先抛异常，右侧未执行；若右侧抛异常，先前已发生的观察仍保留。不能从业务 `number` 猜测整数位宽，也不能把整数位掩码当作布尔运算。

**局部槽位的更新本身也走这些执行路径。** 两个立即求值的操作数分别用 `value++`，右侧读到的是左侧写完后的槽位，最后局部值共加两次。换成 `flag && value++ > 0`，只在 `flag` 为真时自增。三元式也一样，只有选中的分支更新槽位；前缀返回新值，后缀返回旧值，不能只对结果归约却丢掉写入。若读取右侧先抛出异常，捕获者仍能看到左侧已经完成的写入。原生布尔 `&=`、`|=`、`^=` 对同一个已绑定局部槽位读、算、写，右侧不会因左侧真假而短路。

**精确小数的对照**　入口已经取得的精确小数可以参加无副作用的比较。例如 `x + y + z == 0` 和 `x + y - z == 1` 都只是已取得值的数学约束，短路与急切布尔合取的 PERS 相同，且不能用整数整除性把它误判为假。把右项改成 `N.currentTimeMillis() > 0` 后则不同：使用 `&&` 时，整个取时动作仍只在左侧条件为真时发生；使用布尔 `&` 才会无条件取得回执。

**正常返回恒假，也可能已经发出调用。** `active && probe.read(value) > 0 && !active` 的 R 是 `false`。传入 `active = true` 时，先前的外部读取仍在 S 中出现一次。只把 `!active` 移到调用前，R 仍是 `false`，此时 S 为空。把读取换成 `10 / value` 同理，除零是否可能发生取决于计算的位置。[调用在前](../../../e2e/cases/topics/control-flow/control-short-circuit/GuardWithProbe.INSTANCE.allowed/boolean-case-call-before-contradiction/case.yaml) · [矛盾在前](../../../e2e/cases/topics/control-flow/control-short-circuit/GuardWithProbe.INSTANCE.allowed/boolean-case-contradiction-before-call/case.yaml) · [除零在前](../../../e2e/cases/topics/control-flow/control-short-circuit/Guard.allowed/boolean-case-throw-before-contradiction/case.yaml)
