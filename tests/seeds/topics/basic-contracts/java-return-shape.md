# Hello World：对象返回的字段结构

## 设计意图

检验有源码构造的对象如何发布字段结构和字段来源。交换声明或私有名不改结构语义；加入初始化、改字段或构造委托需按真实源码合同另判。

## 输入原始代码

入口构造一个包含两个业务字段的对象并返回。对象类型和字段关系是返回合同的一部分。

```java
class Pair {
    int left;
    int right;

    Pair(int left, int right) {
        this.left = left;
        this.right = right;
    }
}

class PairFactory {
    static Pair make(int value) {
        return new Pair(value, value + 1);
    }
}
```

## AI 预处理结果

**原样通过。** 项目内对象分配与字段赋值是原生计算。显式 `this(...)` 或 `super(...)` 委托、字段初始化式都须按源码顺序执行；即使构造器后来改写字段，先前初始化若有可观察行为也不能略过。不能拿不支持的实现路径当作改写纯净 Java 的理由。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

types:
  Pair:
    fields:
      left: number
      right: number

entry:
  function: src/PairFactory.java#PairFactory.make
  returns: Pair

P:
  parameters:
    value:
      position: 0
      type: number

R: |-
  {
    left: value,
    right: value + 1
  }
```

**预处理要点**：源码可见且类型已闭合的对象结构不需要 AI 另造 record 语法。

**PERS 验收要点**：自定义类型由 `types` 统一定义，PERS 在返回处表达业务字段值，避免无根的宿主类型名。

### 构造器前置语句不改变返回的观察边界

```java
class Pair {
    int left;
    int right;

    Pair(int left) { this.left = left; }
    Pair(int left, int right) {
        int next = left / left;
        this(next);
        this.right = right;
    }
}

class PairFactory {
    static Pair make(int value) {
        return new Pair(value, value + 1);
    }
}
```

`value != 0` 时，调用先算出 `next = 1`，返回 `{left: 1, right: value + 1}`；`value == 0` 时只有 `java.lang.ArithmeticException`，对象字段不属于正常结果。直接调用 `Object` 的无参构造器也可以有接收者无关的标量前置计算；在显式委托前读取 `this.left` 不合法。本例依据 [JLS §8.8.7](https://docs.oracle.com/javase/specs/jls/se25/html/jls-8.html#jls-8.8.7) 区分前置语句和委托后的语句，不证明复杂的早期字段写入。

### 隐式记录构造器按分量顺序绑定实参

将本例的返回类型写成 `record Pair(int left, int right) {}`。`PairFactory.make(value)` 返回 `new Pair(value + 1, value)` 时，完整结果中的 `left` 为 `value + 1`，`right` 为 `value`。入口只读取参数，没有外部调用或状态写入。若源程序只传第一个实参，隐式构造器缺少第二个分量，应在该构造调用处拒绝，且不产生 PERS。
