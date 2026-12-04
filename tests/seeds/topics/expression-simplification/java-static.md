# 表达式基本演算

当前主用例见[表达式基本演算](../../primary/kernel/fundamentals/expression-evaluation/seed.yaml)。本页保留原例及派生场景的来源。

## 设计意图

**测试意图分类**　内核-基础-表达式基本演算

按源码顺序对业务 number 执行加、减、乘、除和余数运算。已知值直接求值，未知入参保留为符号。组合算式按原括号求值，例如对整数先算 (x + 2) * 3，再减去 x；x 为 4 时得到 14。整数商向零截断，余数与商一致，除零保留异常。

取最小闭合静态入口，区分源码整数 token 与无界业务加法。已知常量先求值，入口参数仍保持符号；改变常量一与二应改变 R，不改变入口参数定义。

## 输入原始代码

这是最小的 Java 静态函数案例。函数只读取一个 `int` 参数并返回加一后的值，没有状态写入、外部边界调用、环境读取或异常路径。

```java
class HelloWorld {
    static int addOne(int value) {
        return value + 1;
    }
}
```

## AI 预处理结果

**原样通过。** 入口只读取参数并执行一次整数加法。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/HelloWorld.java#HelloWorld.addOne
  returns: number

P:
  parameters:
    value:
      position: 0
      type: number

R: value + 1
```

本例只观察参数 `value` 和返回值 `value + 1`。

将返回式改为 `missing + value`，但不声明 missing 时，源码没有这个值的绑定。应在源码名称准入处指出 `HelloWorld.addOne` 的未声明值，不执行入口、不产出 PERS，也不能把 missing 补成参数或环境来源。原来只读取已声明 value 的完整 PERS 作为成功对照。

**PERS 验收要点**

- 用无固定大小上限的业务 `number` 统一数值计算，让业务规则摆脱宿主语言的位宽与回绕。
- 最终产物应自行交代“正在解释哪个入口、值从哪里来”，不依赖读者从命令或源码猜测符号含义。
- 结构只承载本例实际存在的信息，纯计算的结果无需被空分区包围。

[第七章的对应原例](../../../../design/chapters/07-PERS登场.md)：第七章的双参加法入口直接验收原例：只有 P 和 R，不凭空补 E 或 S。

## 交付边界：Maven 清单与父 POM

[第四章的零包依赖](../../../../design/chapters/04-AI救赎.md#零包依赖)不只检查项目直接依赖。对相同的 `addOne`，在 profile、依赖管理、构建插件或本地父 POM 声明依赖，都应拒绝交付，不因入口没有调用而放行。父 POM 可以是交付目录内坐标相符且无依赖的文件，此时入口和 PERS 不变；找不到父 POM、坐标不符或要求回仓库取父 POM 时，不得借助本机缓存补齐。

父 POM 也可由交付目录中的 POM 继续提供，坐标按实际继承链核实。清单不是有效 Maven 工程或者父引用成环时，不能判作已核实的零依赖工程。

## 整数字面量由源码决定

同一闭合静态入口原样交付。十进制 `1__000` 得 1000；八进制 `0_7` 得 7；带小写 long 后缀的 `0b1_0000l` 得 16。非十进制原生 int 字面量先按其源码位数解释符号，再把数值交给业务数域，不能据业务数无界把 32 位二进制最高位读成正数。分隔符不能紧贴二进制前缀或整型后缀，二进制有效位不接受 2；这些源码错误不进入执行阶段。

## 原生局部类型推断仍是强类型

`var total = value + 2` 从闭合初始化式推断精确的源码类型，仍由内核执行原来的加法。后续给它赋值必须符合第一次推断出的类型：int 不会因下一次赋值是 long 就变成 long。对布尔、浮点、文本、明确的数组构造和工程内对象也按初始化式判断，初始化不重放。PERS 不增加 var 型。

字符提升、数组长度、对象字段及已知方法返回都按真实的声明类型推断。互斥条件两臂构造同一工程内类型时，后续仍是它的字段访问。从直接构造或工厂返回推断出记录类型，不影响调用真实方法（普通对象方法或记录分量访问器）；隐式访问器读取分量，显式访问器仍执行原方法体。未知时钟调用保留一次原始取得，不因为初始化式参与推断就多取一次。

按 [Java 本地变量声明规则](https://docs.oracle.com/javase/specs/jls/se21/html/jls-14.html#jls-14.4)，var 在这一场景只声明一个带初始化式的变量，不能在声明名后加数组括号、使用裸数组初始化器，或用 null 猜一个类型。初始化式也不能读自己的绑定；final 推断出来的变量仍不能被重绑。

## 嵌套声明按词法作用域绑定

没有 package 声明也按 Java 的嵌套声明找到构造器和类型。当前或外层类中的同名嵌套类型优先于同包顶层类型；已经完整限定的静态调用绑定到它所指明的实际声明。作为接收者的同名局部变量仍是值，不被重新解释成类型限定名。完成这些静态绑定后，构造、读字段和调用全部交给共享内核执行。

## 性能诊断不改变业务结果

把原例改写为先将 `value + 1` 存入局部变量，再返回该变量，仍得到相同的完整 PERS。对同一个闭合入口，用正式 CLI 单独执行两次：默认关闭性能诊断；再通过 `NORMALIZER_PROFILE_LOG` 指定独立文件，同时用 `NORMALIZER_DEBUG_CATEGORIES=kernel_input.stage` 只选加载准备事件。

开启后，日志文件包含一条 `schema=normalizer.profile/1`、类别 `kernel_input.stage` 的 `stage=prepare` 事件，带运行标识、序号、时间戳、耗时及单入口的方法计数。事件不混进标准输出或标准错误；两次 PERS 的原始字节必须相同。只验证耗时是非负整数，不以固定耗时断言性能。参见[排查归一化错误与性能](../../../../implementation/docs/troubleshooting.md)。

### 工程根目录不是入口源码文件

用同一个可编译的静态入口，保留相对入口定位不变，但误把该 Java 文件作为工程根路径。CLI 应在加载时拒绝 `NORM-SOURCE`，说明需要工程目录，不产出 PERS；这里不考察 Java 文件本身是否可执行。

### 包清单的路径必须指向清单文件

工程可以不交 Maven 清单；如果 `src/pom.xml` 实际是目录，正常的 `HelloWorld.addOne` 源码也不能把这个路径当成合法的零依赖清单。CLI 在入口校验阶段指出该路径不是普通清单文件，不执行 Java 入口，也不交付 PERS。

### Maven 父清单也须在提交根目录内

若只交付子模块，它引用的父清单即使真实存在于同级目录，且两个清单都没有依赖，也不是本次工程的一部分。`../parent/pom.xml` 指到提交根之外时，CLI 拒绝这份工程，不读取该父清单来补足项目合同，也不执行正常的 `HelloWorld.addOne`。

### 清单目录不可读时不能宣布零包依赖

同一项目含两个可读且无依赖的 Maven 清单时，最小静态入口正常输出完整 PERS。如果当前运行账户确实无法列出其中一个目录，就不能判断该目录的清单是否符合[零包依赖](../../../../design/chapters/04-AI救赎.md#零包依赖)。CLI 应在清单阶段报输入错误，指出无法读取的相对目录，不输出 PERS；不要把无法检查当成没有依赖，也不要归为内核故障。

正式 CLI 诊断与文件边界用同一静态入口作对照：纯输入完整交付；实际文件类型、路径身份、宿主参数或结果通道异常应显式失败，不产生部分 PERS。诊断目录可单独用 errors 检查。

## 整数商与余数

检验合法 Java 整数常量的带符号商、余数、边界和零除数。先取到操作数，再按整数语义执行；未满足非零域不能假造 R，异常处理仍由源码确定。

### 输入原始代码

把整数商与余数放在不同位，可辨认负数是否错误地向下取整或取了非负余数。

```java
class CanonicalQuotient {
    static long signed() {
        return (-13 / 5) * 10 + (-13 % 5);
    }
}
```

**原样通过。** 商为 `-2`，余数为 `-3`，归一化由内核执行，AI 不预填答案。等价的局部变量写法得到同一个常量。

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalQuotient.java#CanonicalQuotient.signed, returns: number }
P: { parameters: {} }
R: '-23'
```

### 超出宿主字长的结果仍是精确整数

```java
class CanonicalQuotient {
    static long large() { return -9223372036854775808L / -1L; }
}
```

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalQuotient.java#CanonicalQuotient.large, returns: number }
P: { parameters: {} }
R: '9223372036854775808'
```

这里遵循普通业务整数的无回绕约定；不宣称是 Java `long` 机器字回绕。右操作数仍必须是合法、已取得的整数。

### 除以零不产生正常返回值

```java
class CanonicalQuotient {
    static int guarded(boolean fail) {
        if (fail) return 5 / 0;
        return 7;
    }
}
```

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalQuotient.java#CanonicalQuotient.guarded, returns: number }
P: { parameters: { fail: { position: 0, type: bool } } }
R: '7'
throws:
  - { type: java.lang.ArithmeticException, when: fail }
```

真实异常只在原路径发生。`% 0` 同样抛该异常；若在入口内捕获，则执行原 handler。

```java
class CanonicalQuotient {
    static int caught() {
        try { return 7 % 0; }
        catch (ArithmeticException ignored) { return 11; }
    }
}
```

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalQuotient.java#CanonicalQuotient.caught, returns: number }
P: { parameters: {} }
R: '11'
```

本例检验两端都是已知整数时的常量折叠，不把这一条件当准入限制。`input / 5` 中的商若不能折叠，仍按源程序的整数除法语义表达，不猜一个常量。商的向零截断、余数符号和零除数异常见 [JLS §15.17.2–3](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.17.2)；普通业务整数不套用其中的宿主溢出例外。


### 符号被除数仍交付向零截断的整数商

`static long signed(int input) { return input / 5; }` 先作整数除法再拓宽；除数固定非零，没有异常路径。

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalQuotient.java#CanonicalQuotient.signed, returns: number }
P: { parameters: { input: { position: 0, type: number } } }
R: QUOTIENT(input, 5)
```

例如 `-6 → -1`，`-4 → 0`。这里没有环境读取或写入。


#### 符号余数保留向零截断和零除数异常

```java
class CanonicalQuotient {
    static int remainder(int input, int divisor) {
        return input % divisor;
    }
}
```

**原样通过。** 在 `divisor != 0` 的正常完成域，余数等于被除数减去除数与向零截断商的乘积。已经取得的两个值可以在同一表达式中复用，不重新执行它们的源码。复用 [业务数值的精确合同](../../../../design/chapters/06-业务至上.md#bf-02-业务数值的精确合同)中的 `QUOTIENT`，不用新增一种 IR 原生操作。例：`-13 % 5 = -13 - 5 × (-2) = -3`，不是向下取余。

```yaml
schema: normalizer.pers/1
entry:
  function: src/CanonicalQuotient.java#CanonicalQuotient.remainder
  returns: number
P:
  parameters:
    input: {position: 0, type: number}
    divisor: {position: 1, type: number}
R: input - divisor * QUOTIENT(input, divisor)
throws:
  - {type: java.lang.ArithmeticException, when: divisor == 0}
```

把除数固定成 `5` 时，不再有异常分支，R 是 `input - 5 * QUOTIENT(input, 5)`。乘法中已取得的标量（零次运算）排在商（一次运算）前面。

在非零除数域，`0 / divisor` 和 `0 % divisor` 都化简为 0；`divisor == 0` 的异常不能跟着删掉。整数对 `-1` 取余也是 0，除数已知非零，不添加异常。

同理，在 `divisor != 0` 且乘法按精确整数执行时，`(input * divisor) / divisor` 化为 `input`，对应余数为 0。若因子实际是 `divisor + 1`，或乘法有位宽回卷合同，就不能约去。
