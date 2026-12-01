# Hello World：对象参数与多字段对象

## 设计意图

检验对象参数的多字段观察而非把整个对象当成原始符号。改变读取字段会改变具体依赖；重命名局部引用不改变字段路径，两个对象同型也不自动同身份。

## 输入原始代码

入口接收 `SummaryRequest`，计算并返回 `Summary` 的三个字段。按[统一业务类型合同](../../../../implementation/contracts/pers/schema.yaml)，普通类型默认非空，因此本例的请求对象非空；允许空值的入口须显式声明 `SummaryRequest?`。

```java
class Summary {
    int raised;
    int selected;
    int delta;

    Summary(int raised, int selected, int delta) {
        this.raised = raised;
        this.selected = selected;
        this.delta = delta;
    }
}

class SummaryRequest {
    int value;
    int limit;
    int fallback;
}

class Calculator {
    static Summary summarize(SummaryRequest request) {
        int raised = request.value + 1;
        int selected = raised > request.limit ? raised : request.fallback;
        int delta = selected - raised;
        return new Summary(raised, selected, delta);
    }
}
```

## AI 预处理结果

**原样通过。** 输入字段、三元表达式和返回对象的构造器都有源码定义。

**预处理要点**：源码已有的业务类型应继续作为字段与结构的依据，预处理不应先抹掉类型，再用另一套字段合同重建它。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

types:
  SummaryRequest:
    fields:
      value: number
      limit: number
      fallback: number
  Summary:
    fields:
      raised: number
      selected: number
      delta: number

entry:
  function: src/Calculator.java#Calculator.summarize
  returns: Summary

P:
  parameters:
    request:
      position: 0
      type: SummaryRequest

R: |-
  {
    raised: 1 + request.value,
    selected: CASE
      WHEN request.limit < 1 + request.value THEN 1 + request.value
      ELSE request.fallback
    END,
    delta: CASE
      WHEN request.limit < 1 + request.value THEN 0
      ELSE request.fallback - (1 + request.value)
    END
  }
```

`P.parameters.request.type` 引用源码中的 `SummaryRequest`，`entry.returns` 引用源码中的 `Summary`。`types` 给出这两个类型的字段及其业务类型。一个 `R` 给出返回对象的 `raised`、`selected` 和 `delta` 如何由输入算得。PERS 保留字段之间的业务关系，`Summary` 构造函数、字段赋值顺序和 Java 对象布局不成为额外的 PERS 层级。本例的构造器只将参数赋给三个字段，没有独立的业务副作用；原方法也未通过对象身份参与判断，因此最终表达可以直接给出返回内容。

**PERS 验收要点**

- 输入归属由来源决定。调用者传入的复合值仍是一个业务输入，不因访问字段就变成系统已有状态。
- 自定义类型在最终产物中应有定义和源码依据，让业务类型的名称与字段结构一同可读。
- 复合返回应直接表达各字段之间的业务关系，避免构造过程和重复记录遮蔽这些关系。
- 可空性属于统一业务类型合同：普通类型默认非空，`?` 才允许空值。显式可空时必须保留相应的返回或异常行为。

字段的声明类型与可见性各管一件事。不同顶层类即使同包，也不能读取彼此的私有字段；在这样的 Java 输入中没有可归一化的返回值。同一个顶层类中的两个嵌套类则可以访问彼此的私有字段。若其中一个类构造 `Box(amount)`，另一个通过合法字段访问返回它刚写入的 `value`，归一化仍得到 `amount`，不把局部对象变成 E 或 S。

普通子类继承父类的可访问实例字段。若新建子类对象后向继承的整数字段写入 7，再从同一对象读取，返回 7；这不是异常继承，也不产生外部状态或动作。

调用方法和构造对象也遵循同一可见性规则。不同顶层类不能调用 `Box` 的私有构造器或私有 `twice` 方法；在同一个顶层类下，这两次调用可以合法发生。正常执行时，只有方法实际返回的 `amount * 2` 进入 R。

## 普通对象的 final 实例字段

在工程内普通类中，字段初始化式，或构造器对空白 final 字段的一次确定写入，决定对象后续读到的值。从构造器参数直接写入或用它们计算后再写入，内核都按原式求值，再执行真实写入和读取。静态检查只证明确定赋值，不把初始化表达式当成已运行过的值。没有同名局部或参数遮挡时，`field = value` 与 `this.field = value` 写的是同一个字段；有遮挡时则不能从拼写猜字段被初始化。

**实例字段与类同名时，先绑定字段。** 若 `Worker` 的已初始化字段 `Tools` 类型为 `Local`，实例方法里的 `Tools.change(value)` 使用该字段；不调用工程中同名类 `Tools` 的静态方法。若 `Local.change` 返回 `value + 1`、类方法返回 `value + 100`，实例调用取前者；静态入口里无同名绑定时，`Tools.change(value)` 仍正常选择后者。

**直接从实例字段调用生成的记录访问器。** 若 `this.Units` 持有由入参 `value` 构造的 `Amount`，`this.Units.units()` 读取该记录的实际成员，R 为 `value`。先把该字段保存到本地变量再调用访问器，结果也相同；同名类 `Units` 的静态方法不是接收者。

同一字段漏赋值、重复赋值，或已有初始化式又在构造器重写，不能作为合法输入交付。构造之后通过原变量或别名改 final 字段都不合法；方法的同名参数可以照常改自己的局部绑定，不影响对象内的字段。这里不把 final 当作移除构造器或所有局部对象的依据。

## 在刚构造的对象上调用方法

`new Amount(value).read()` 先构造 Amount 实例，再在该实例上执行 read。将同一实例先绑定到一个局部变量再调用，结果不变。目标是实际构造的类，工程中另一个同名 read 方法不会被选中。

`new Amount(1).plus(unavailable())` 若构造器先抛异常，就没有继续求值方法实参，也没有调用 plus。若构造成功且随后真正进入无源码的实例方法，则报告该实际调用，不能因知道接收者类型而编出方法体。两种情况不共享诊断。

对闭合的被动 record，直接构造后调用生成的 accessor 仍取得对应位置的分量。构造实参如果先抛异常，就没有可供读取的记录，不返回字段默认值。

**显式 record accessor 不是隐式字段读取。** `record Amount(int primary)` 中若写了 `public int primary() { return this.primary + 1; }`，`new Amount(value).primary()` 仍先构造实参和记录，再执行实际方法体，结果为 `value + 1`。同一记录里未覆盖的另一分量仍走生成的 accessor；同名但参数数不同的普通实例方法不是该 accessor。方法内若读取时钟或直接抛出未检查异常，保留这次读取或抛出，不因方法同名而把它省略，也不把私有字段开放给记录外的普通调用方。

根据 [Java 语言规范 §8.10.3](https://docs.oracle.com/javase/specs/jls/se21/html/jls-8.html#jls-8.10.3)，显式 accessor 必须是公有、非静态、非泛型的无参方法，不能声明 throws，且返回类型必须与分量声明绑定到同一类型。`String` 和未被遮蔽的 `java.lang.String` 是同一种类型；`int` 与 `long` 不因归一化后都代表业务数值就可以互换。

**record 的两种显式规范构造。** 普通形式 `Amount(int primary) { this.primary = primary + 1; }` 直接写分量；紧凑形式 `Amount { primary += 1; }` 先改的是构造器参数，正常完成后才按声明顺序把最终参数写入分量。两者对 `new Amount(value).primary()` 都得到 `value + 1`，原生代码原样交付。紧凑构造在 `primary < 0` 时若先抛异常，该路径没有隐式分量写入，也不会进入 accessor；条件分支在正常完成的各条路径仍须各初始化一次。分支把负值置零时，按 [CF-04 的整数两臂](../../../../design/chapters/08-统一定形.md#cf-04-完整二分-case)定形为 `CASE WHEN value > 0 THEN value ELSE 0 END`。

[JLS §8.10.4](https://docs.oracle.com/javase/specs/jls/se21/html/jls-8.html#jls-8.10.4) 区分显式普通形式和紧凑形式。普通规范构造的参数名、类型与分量对应且不能声明 throws；紧凑构造不能写 `this.primary` 或显式 return。缺失或重复初始化不能拿默认的 0 冒充完成的记录。

**方法名不会把应用调用变成标准库。** 工程内的 `Matcher.equals(int)` 是闭合得见的普通方法；入口调用它时，按实际接收者和参数类型选择已声明的方法体，由引擎执行。另一个独立工程中定义 `equals(boolean)`，仍传递真实布尔参数。不因为叫 `equals` 就当作文本比较。反面：允许 `String` 作值载体，不表示 `String.equals` 已登记为规范源码的可调用标准操作；找不到已确认合同，应按「AI救赎」拒绝，不选一个名称相似的实现。

**同名同参数个数仍要按声明绑定。** 新构造的工程内对象上，若实参的原生基本类型与一个可见方法的全部形参完全相同，应绑定该声明，而不按声明顺序猜测。 `equals(int)` 与 `equals(boolean)` 是两个不同声明；同样，`value(int)` 与 `value(long)` 可接收同为业务 number 却源码类型不同的参数。若实参从 `N.currentTimeMillis()` 取得，静态绑定可使用声明的 `long` 类型，不能预先求出时间；真实读取仍在内核按调用顺序发生。若仅凭这组精确证据无法区分两个候选，不把同参数个数当成合法绑定。

**简单字段赋值先取得接收者，再取得右值。** 在 `get(box).value = sample()` 中，get 返回原有局部对象，右值写入同一对象；通过 box 回读应观察到该次写入。如果计算接收者的构造实参先除零，就没有调用右值。若接收者已经正常取得（即使值是 null），先算右值，再由字段赋值按实际语义触发空指针。右值抛出时不写入，也不回滚接收者计算时已经发生的时钟读取。参见 [JLS §15.26.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.26.1)。

**整数复合字段赋值保存的是同一个接收者和旧值。** `get(box).value += sample()` 只执行一次 get；在执行 sample 前先取得旧字段，写回时仍是该次 get 返回的对象。即使 get 和 sample 各有一次相同的时钟操作，也应分别记录，不能把 get 多执行一遍。get 返回 null 时，读取旧字段先失败，不能像简单赋值那样先执行右值。参见 [JLS §15.26.2](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.26.2)。

**接口的静态函数按声明者绑定。** 纯净源码可写 `Helpers.shift(value)` 直接调用接口内有函数体的静态方法。它不需要对象，也不进入有效虚方法候选；子接口不继承该静态方法。接口默认方法可以显式调用 `Rule.shift(value)`，并仍通过真实接收者执行其中的实例调用。一个已有抽象方法的接口可附带一个有函数体的公开静态方法，Lambda 的目标仍是那一个抽象方法。

**接口内部辅助声明属于词法作用域。** `Rule` 的默认方法可不加限定地调用本接口的静态辅助方法；私有实例方法用本次调用的接收者，但绑定到 Rule 自己的声明，不会选中具体类里的同名方法。私有与静态方法不进入虚派发候选，不被子接口继承。它们也不能与本可访问的父接口公开实例方法同签名并把后者藏起来；这是源语言非法，而不是选一个执行。参见 [JLS §9.4.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-9.html#jls-9.4.1)。

**返回已装配实例本身。** 若入口由 `Beans.ENTRY` 定位，实例的 `final int amount = 7` 已由可见源码确定，`return this` 的记录快照必须包含 `amount: 7`。入口不接收参数，不读取外部状态，不触发新的构造或写入。不能因为入口接收者预先装配，就把它的字段快照当成空布局。

**类名限定的装配字段。** `Holder.INSTANCE.adjust(value)` 先选择 `Holder` 声明的静态装配字段 `INSTANCE`，再按实参选择该对象的方法。即使在 `INSTANCE` 前另声明了普通实例字段，它也不是该限定名的候选，且调用没有构造 `Holder`。若同一对象的 `adjust(value)` 返回 `value + 3`、`adjust()` 返回 4，两次返回值相加仍是 `value + 7`。

### 被调用的装配实例保留自己的 `this`

`Calculator` 用 `Tariff.RETAIL.quote(units)` 调用已装配对象。`Tariff.selected()` 返回的是这次报价的接收实例，不是静态入口对象；因此在 `quote` 中，`selected() == this` 恒真，正常返回仍为 `units * 2`。例如输入 3 必须返回 6，且不会产生新的环境读取或写入。

**无接收者的重载不借用同名局部变量。** 在 `Calculator` 内，`adjust(value)` 没有显式接收者，按当前类的声明和 `value: int` 绑定到 `Calculator.adjust(int)`。即使该作用域有变量 `Worker Calculator`，且 `Worker.adjust(int)` 也存在，这个调用不变成 `Calculator.adjust(value)` 的实例调用，也不改选同元数的 `Calculator.adjust(boolean)`。若正确的方法加 7、Worker 的方法加 100，入口结果为 `value + 7`；局部的空对象构造不产生外部观察。
