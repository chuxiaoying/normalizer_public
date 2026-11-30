# Hello World：对象结构相等与引用身份相等

## 设计意图

对照同字段值的独立分配、同一对象的两个别名以及有条件取得的引用。结构相同不等于同一身份；互换纯比较两边也不改原求值顺序。

本种子用同一组 `Box` 输入对照两种不同的业务判断。字段值相同不代表两个对象是同一个实例。

已声明非空的借用对象与一个已存为 null 的局部 Object 比较，结果仍然确定；不能仅识别比较式里的字面量 null。

## 结构相等的输入原始代码

```java
class Box {
    int value;
}

class Identity {
    static boolean sameValue(Box left, Box right) {
        return left.value == right.value;
    }

    static boolean sameIdentity(Box left, Box right) {
        return left == right;
    }
}
```

## 结构相等的 AI 预处理结果

**原样通过。** 字段比较是原生 Java 的纯表达式。AI 不把字段比较改成引用比较。

**预处理要点**：对象字段的结构关系和对象身份是两种独立语义，预处理不能因为参数类型相同就替换比较方式。

## 结构相等的归一化最终结果

```yaml
schema: normalizer.pers/1

types:
  Box:
    fields:
      value: number

entry:
  function: src/Identity.java#Identity.sameValue
  returns: bool

P:
  parameters:
    left: { position: 0, type: Box }
    right: { position: 1, type: Box }

R: left.value == right.value
```

## 引用身份的输入原始代码

```java
class Box {
    int value;
}

class Identity {
    static boolean sameValue(Box left, Box right) {
        return left.value == right.value;
    }

    static boolean sameIdentity(Box left, Box right) {
        return left == right;
    }
}
```

## 引用身份的 AI 预处理结果

**原样通过。** `left == right` 是 Java 原生的引用身份判断。AI 不把它化成字段比较，也不替工程猜测两个对象的内容是否相等。

**预处理要点**：引用身份必须沿对象分配和别名关系进入统一 IR，不能用结构字段相等代替身份合同。

## 引用身份的归一化最终结果

交换比较两端或改变两个命名参数的声明先后，不改变身份关系与 R 中的唯一排序。声明变化仍要在 P 的 position 中体现。比如从左到右的形参变成 `(Box right, Box left)`，R 仍按公开路径写为 `left == right`，不能按内部引用的构造顺序写成反向。

```yaml
schema: normalizer.pers/1

types:
  Box:
    fields:
      value: number

entry:
  function: src/Identity.java#Identity.sameIdentity
  returns: bool

P:
  parameters:
    left: { position: 0, type: Box }
    right: { position: 1, type: Box }

R: left == right
```

**PERS 验收要点**：PERS 必须保留比较对象的层级。相同字段内容可以来自两个不同对象，身份判断不能被结构化简化吞掉。

## 多个身份判断的顺序也与引用分配顺序无关

每个对象引用都是已经取得的输入。这里保留两个真实身份判断，不把不同对象合并；先各自定形，再比较两个总布尔项的完整结构。两项的成本、运算符和合同相同；递归比较左操作数时，前几级仍打平，才按同一类别的公开参数名判出 `amber` 在 `yellow` 前。参数声明从 zebra 开始不改变这个结果。

```java
class Box { int value; }
class Identity {
    static boolean samePairs(Box zebra, Box yellow, Box blue, Box amber) {
        return zebra == yellow && blue == amber;
    }
}
```

**原样通过。** 不改源码求值次序；符号取得后的纯布尔结果才可排序。

```yaml
schema: normalizer.pers/1
types:
  Box: { fields: { value: number } }
entry: { function: src/Identity.java#Identity.samePairs, returns: bool }
P:
  parameters:
    zebra: { position: 0, type: Box }
    yellow: { position: 1, type: Box }
    blue: { position: 2, type: Box }
    amber: { position: 3, type: Box }
R: amber == blue AND yellow == zebra
```

### null、局部分配与借入引用的对照

新对象和 null 比较时，等号为假、不等号为真；把 null 放左边或右边不改变结果。可空入口引用则不能折成常量，`null == left` 规范成 `left == null`，`left != null` 保留反向判断。这些源码对照不新增 S 或异常。

引用身份来自实际分配或借入的来源，仅凭编号不同不能证明两份引用都来自新分配。以[用来源证明引用身份](../../../../design/chapters/03-数学化简.md#ma-07-用来源证明引用身份)裁决。

结构观察也应区分成员名和内核操作：借用 Box 中声明的整数属性 `length` 仍从对应的 Box 入参读取，两个字段按其原拥有者比较；名字不能触发数组基数计算。


**完整身份分区对照。** 两个已取得布尔值 `chooseA`、`chooseB` 各自为真时选 `right`，为假时选 `left`。若两布尔值相同，必选同一个引用；否则只有 `left` 与 `right` 本来是同一引用时才相等。因此两种比较方向均得到 `R: chooseA == chooseB OR left == right`，布尔等值按 CF-02 合同键排在前。字段相同而引用不同时，选边不同仍返回假。

**字段读取对照。** 如果分支在两个已有对象之间选择接收者，再读取字段，字段值应来自该分支实际选中的对象。名字相同的字段不是同一个绑定，也不能在选择前把两个字段合成一个值。

### 宽引用也判断同一对象

两个 `Object` 入口值按真实引用身份比较；它们可能是同一个对象，也可能都为 `null`。把一个入参的静态类型收窄为工程类 `Box` 仍不能猜测两份借入值彼此独立，交换运算符的两端也不改变此点。反之，一次新分配不可能与入口已经持有的那个引用相同，左右两种比较顺序都能由分配来源定论。

零组件 `record Marker() {}` 也不例外：连续两次 `new Marker()` 并不因为没有字段可供比较而等同；把一次新分配保存到两个局部名称，则确实指向同一对象。这里验收原生 `==`，不替换成结构的 `equals`。

**判别例。** 两个新对象初始值相同。用输入条件选出其中一个引用，再经该别名写一个字段：只有被选对象的字段变化。之后读取第一个对象能区分所选路径，局部对象的写入不凭空成为对外的 S。

**构造与别名。** 初值、构造器修改和后续实例方法读到的是同一对象。构造器如果先抛出，就不取得已完成的接收者，也不调用后续方法。

**宽声明不能抹掉已经知道的运行时类型。** 把已取得的非空 `String` 赋给 `Object`，不会让它变成 `Box`。如果一端选择两个文本之一，另一端是 `Box`；或者一端选择两个 `Box` 之一，另一端是已经放进 `Object` 的文本，两种比较顺序都返回 false。这里可断定类型互斥，不同于两个本来可能指向同一对象的宽入口引用。

### 条件引用与不同文本常量不可能同一

若已取得的 `status` 是 `completed ? "paid" : null`，则 `status != "unpaid"` 恒真。非空路径中的两个文本常量不同，一个对象不可能同时表示这两个值；空路径则比较 `null` 与非空引用。这不允许把任意两个内容相同的文本对象视为同一引用，照样保留入口参数 `completed`。

**入口接收者也保留已知的运行时类型。** 若入口由 `new Identity()` 装配，`Object receiver = this` 不会抹去这个事实。与另一个互不继承的具体类 Box 的借入实例作引用比较，结果恒为 false。这里根据的是两个类型互斥，不是把所有装配对象与借入引用都假定为不同实例。
