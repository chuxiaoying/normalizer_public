# Hello World：只有显式标记的实例字段进入状态

## 设计意图

区别显式状态字段、普通局部和同名参数。只有真实标记和绑定才产生 E 与对应 S；改变字段写入次序或非交换运算的操作数可能改变结果，不用名字推断状态。

状态名称和 E 中的所属类型由同一字段决定。写出完整的标记名或使用空括号不改变 E；引入同名局部变量也不会改变 `this.value` 的接收者。

叶字段必须沿真实的名义类型解析。两种不同记录都有 units 时，写 zebra.units 不改变 amber.units；标量状态为布尔时，取反写入仍保持原字段身份和 bool 值域。

## 输入原始代码

`Counter.value` 是入口已有的可变状态。方法只读取它并加一，实例方法本身和 `this` 不自动声明状态。

```java
import normalizer.intrinsics.N;

class Counter {
    @N.EntryState
    int value;

    int read() {
        return this.value + 1;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
```

## AI 预处理结果

**原样通过。** 状态身份已由 `@N.EntryState` 标记交付，入口从已装配的 `Beans.ENTRY` 取得对应实例。AI 不把实例方法改写成静态函数，也不额外生成 receiver 参数。

**预处理要点**：状态边界由显式标记建立。没有标记时，字段、`this` 和类型名都不能让工程猜测系统状态；已经有标记时，预处理不再改写宿主语言结构。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Counter.java#Beans.ENTRY.read
  returns: number

P:
  parameters: {}

E:
  value:
    kind: state
    source: src/Counter.java#Beans.ENTRY.value
    type: number

R: value + 1
```

**PERS 验收要点**：E 记录入口已有状态的来源，P 只记录调用输入。状态与参数的职责由标记和来源合同决定，不靠 `this` 的语法形式推断。把只读入口改成先执行 `this.value = this.value + 1` 再返回 `this.value` 时，E 仍记录入口的旧状态，S 恰有一次写入，R 读到刚写入的值；写入的依据是原字段和实际执行，而非接收者拼写。

如果先用 `Counter alias = this` 保存入口接收者，再执行 `alias.value = increment`，写入仍针对 `Beans.ENTRY.value`。随后比较 `alias.value == increment` 为真；P 保留入参，E 保留状态来源，S 恰有这次写入。

接收者别名同样保留布尔和文本字段的声明域。写入后读取同一字段，返回本次写入的 input；P 声明 input，E 声明旧状态来源，S 记录一次写入。字段、形参和返回都允许空值时，text? 仍允许写入并返回 null，不用空串替换。记录型状态允许写其字段，不能经接收者别名整体替换已声明的记录根；后者拒绝分析且不生成 PERS。

如果 `app.Beans` 的静态块在启动时把另一包内公开的 `@N.EntryState` 字段 `ENTRY.units` 设为 10，分析 `Beans.ENTRY.read` 时仍从该次入口的 E 读取 `units`。启动值不是本次输入，启动写入也不是本次 S。字段标记只定义状态边界，不改变 Java 可见性；把这项跨包字段改成私有，原静态块不能再直接写入。

## 未观察的字段不参与局部语义指令

已装配的 `Counter` 里保留一个未被选中方法读取或写入的普通整数字段。若入口仅按[关系代数的区间计数](../../../../design/chapters/05-关系代数.md)求 `count from [12, 14)` 并返回局部结果，指令的符号全部就地绑定，不需要入口字段快照。按 [AI-11](../../../../design/chapters/04-AI救赎.md#ai-11-分析副本先通过静态校验) 验证实际绑定；R 是 2，没有 E 或 S。不应因为同一类恰有一个未观察字段就拒绝，也不应加标记将它伪装成被读取的状态。

## 提前返回的路径不写状态

把入口改为 `void incrementIfRequested(boolean apply, int amount)`。当 `!apply` 时立即 `return;`，其余路径执行 `this.value = amount + this.value;`。两条路径都正常完成，所以 R 是 `void`；按 [PERS-02](../../../../design/chapters/07-PERS登场.md#pers-02-动作的时点与顺序)，S 只在 `apply` 为真时写入 `value + amount`，不在另一条路径写回旧值。这里 `value` 是入口快照，`amount` 是参数；两者的类型和结构相同时，先按[绑定身份](../../../../design/chapters/08-统一定形.md#cf-02-共享结构与顺序)比较来源类别，再比同类的名字。

## 两条已取得的状态字段按公开路径排序

```java
import normalizer.intrinsics.N;
class Quota { int units; }
class Counter {
    @N.EntryState Quota zebra;
    @N.EntryState Quota amber;

    int readPair() {
        return zebra.units + amber.units;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
    static {
        ENTRY.zebra = new Quota();
        ENTRY.amber = new Quota();
    }
}
```

**原样通过。** 两个状态均为入口已取得的对象，不读真正的端口，不执行写入。两条数值可以在计算结构中交换，记录仍各自引用原状态字段。调换源码读取或字段声明的先后，不改变唯一 R。

```yaml
schema: normalizer.pers/1
entry: { function: src/Counter.java#Beans.ENTRY.readPair, returns: number }
P:
  parameters: {}
E:
  zebra: { kind: state, source: src/Counter.java#Beans.ENTRY.zebra, fields: { units: number } }
  amber: { kind: state, source: src/Counter.java#Beans.ENTRY.amber, fields: { units: number } }
R: amber.units + zebra.units
```

装配若改为 `new Counter(7)`，且构造器用参数给已声明的 `this.value` 赋值，仍选择同一已装配入口。7 属于启动时的初值，不是每次调用前的值。P 仍为空，E 仍是当次 `Beans.ENTRY.value`，R 为 `value + 1`，本次调用不产生构造器写入。

重复导入同一个 `normalizer.intrinsics.N` 不会改变标记的归属；这和两个不同类型争用名字 `N` 不同。

再增加一个合法的无参构造重载 `Counter() {}`，`new Counter(7)` 仍唯一定位原来的一参构造；P、E、R 保持不变。反过来，若静态装配写成 `new Counter(7, 9)` 却没有两参构造，入口拒绝，不能挑一个现有重载来假定接收者已经装好。

### 状态来源和可空性各管一件事

同一个文本字段上的 `@N.EntryState` 标记入口快照的来源，`@N.Nullable` 标明快照可以为 `null`。例如入口先保存旧的 `label`，再清空字段，最后用条件选择返回旧值或调用方给的 `fallback`：旧标签在 E 中是 `text?`，清空在 S 中写入 `null`，R 比较的是原快照而不是刚写入的值。交换标记顺序不改变 PERS；若合同未允许字段为空，则拒绝写入 `null` 的输入，不能通过省略该写入制造结果。

把合法对照中的无参 `@N.Nullable` 改为带参数的 `@N.Nullable(reason = "source metadata")`，不能从普通参数推定可空合同，也不能忽略这个不合法标记而把原来的状态读写照常分析。按 [AI-11](../../../../design/chapters/04-AI救赎.md#ai-11-分析副本先通过静态校验)，准入应报告该源码字段声明不能成立，不生成 PERS。
