# Java 常量数组：按源码位置执行，不按元素值排序

当前主用例见[集合容器](../../primary/kernel/collection-types/collection-container/seed.yaml)。本页保留原例及派生场景的来源。

## 设计意图

**测试意图分类**　内核-集合类型-集合容器

检验常量数组按源码位置、长度与边界执行。零长、首项、非零索引和越界是不同观察；构造、后续绑定和访问不能丢失实际元素类型。直接观察构造表达式的 `.length` 时，也要先执行初始化，不能只数出逗号分隔的元素。两个值相等仍各占一个位置；空数组的索引 0、Java int 的最小和最大索引均按实际长度检查，不能回绕成有效槽或在未执行读取的路径生成异常。

## 输入原始代码

数组里的两个数是按位置记录的十位和个位，不能交换。带长度的分配与带一个初始元素的写法不是同一种分配。

```java
class CanonicalArray {
    static int digits() {
        int[] values = {2, 7};
        return values[0] * 10 + values[1];
    }
}
```

## AI 预处理结果

**原样通过。** AI 保留原生初始化、数组长度与读取位置，不提前算出常量。显式写成 `new int[]{2, 7}`，或者在最后一个元素后保留合法的尾逗号，归一化合同相同。带括号的整数比较作为元素表达式的一部分时，逗号仍分隔数组元素。 `int[] values` 与 `int values[]` 给同一个声明类型；在 `int first, values[]` 里，后置括号只属于 `values`（[JLS 10.2](https://docs.oracle.com/javase/specs/jls/se21/html/jls-10.html#jls-10.2)）。

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalArray.java#CanonicalArray.digits, returns: number }
P: { parameters: {} }
R: '27'
```

显式 `new int[]{…}` 或 `new int[n]` 不能交给 `long[]` 变量，即使后面只读取长度，且不论这是声明初始化还是后续赋值。源码的元素类型必须保留到赋值校验，不能因为两者都可能投影成业务数字数组，就把两个 Java 类型混为一个（[JLS 4.10.3](https://docs.oracle.com/javase/specs/jls/se21/html/jls-4.html#jls-4.10.3)）。

这两个位置的权重不同。把字面量改成 `{7, 2}`，必须得到 `72`，不能套用加法的交换律给数组元素排序。

## 长度分配与单元素初始化不能合并

```java
class CanonicalArray {
    static int sized() {
        int[] values = new int[3];
        return values.length * 10 + values[0];
    }
}
```

**原样通过。** 只给出长度时，三个整数槽都以零初始化，所以返回 `30`。替换为 `new int[]{3}` 时，只有一个槽且值为 3，必须返回 `13`。空数组只可读取长度，索引越界是 Java 异常，不是返回 null 或补零。

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalArray.java#CanonicalArray.sized, returns: number }
P: { parameters: {} }
R: '30'
```

## 直接读取新数组的长度，先执行元素初始化

读取 `(new int[]{}).length` 得到 0；`(new int[]{2, 7, 11}).length` 得到 3。这里没有局部数组绑定，长度只取决于元素个数，不取决于元素值的大小或排序。

借入的二维数组也保留外层的长度。入口 `static int sized(int[][] rows) { return rows.length; }` 的 P 保留 `rows: number[][]`，R 为 `LENGTH(rows)`；例如 `[[1, 2], [], [3]]` 的长度是 3（外层位置数），不读取或展开任何一行，没有新的 E 或 S。

按 [JLS §10.6](https://docs.oracle.com/javase/specs/jls/se25/html/jls-10.html#jls-10.6)，同一初始化式内的元素从左到右求值，某个元素失败后不会继续求后面的元素，也不能读到长度。因此 `(new int[]{(new int[]{2})[1], (new int[-1]).length}).length` 首先抛出越界异常；交换两个元素后首先抛出负长度异常。若元素只在某个输入条件下越界，正常路径仍可读取长度，异常路径才执行该类型的捕获分支。 在 `{probe.read(10), fail ? (new int[]{2})[1] : 5, probe.read(30)}` 中，第一条外部调用无条件发生，第二条仅在 `fail` 为假时发生，且两条保持顺序。正常返回 3，捕获路径返回 42；不因读取长度而提前观察、折叠或丢弃调用。即使不观察元素值，`new int[]{true}` 的非法类型也必须在源入口拒绝。

## 数组失败与正常返回分开表达

```java
class CanonicalArray {
    static int guarded(boolean fail) {
        if (fail) return (new int[]{2, 7})[-1];
        return 7;
    }
}
```

**原样通过。** 唯一正常结果是 7；仅在 `fail` 为真时发生下标越界。它不会生成一个值为 0、null 或 7 的正常分支。若改为求 `(new int[-1]).length`，异常变成负长度分配，guard 仍然相同。在入口内捕获该运行时异常则按源码执行 fallback。 已能由数组操作隐式产生的异常可按其已知 Java 类型捕获：越界可匹配 `ArrayIndexOutOfBoundsException` 或其[父类 `IndexOutOfBoundsException`](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/lang/ArrayIndexOutOfBoundsException.html)，负长度匹配 `NegativeArraySizeException`。这是类型名称解析，不额外接纳这些类的任意构造或载荷。

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalArray.java#CanonicalArray.guarded, returns: number }
P:
  parameters:
    fail: { position: 0, type: bool }
R: '7'
throws:
  - { type: java.lang.ArrayIndexOutOfBoundsException, when: 'fail' }
```

本组验收是封闭 Java `int[]` 初始化、长度、按位读取和相关异常。它不把可变 Java 数组当成不可变 Vector，也不扩展到逃逸数组或任意符号化的分配长度。下文只测局部身份和局部写入的可观察结果。

按 [SE-01](../../../../design/chapters/01-符号执行.md#se-01-按源码执行并维护真实状态) 执行 `int[] row = {7}; int[][] mixed = new int[][]{row, {2, 3}};` 后，外层长度为 2。第零项仍是 `row`；随后把 `row[0]` 写成 9，再读 `mixed[0][0]` 得 9，`mixed[1][0]` 仍是 2。不能因源码一项是表达式、另一项是初始化简写而颠倒次序或复制行。只返回上述局部标量时不额外发布 S。

**选择后再观察。** 若两臂分别是独立分配的 `{7}`，先用布尔参数选数组，再和第一份比较，比较结果只由选择决定，不能因内容相同返回恒真。若第二份改为空，再读第零项，则只有选到空数组才越界。可空参数在空分支显式返回 0 时，只有非空分支读取长度。这里三种观察分别是局部身份、元素和长度，不改写成集合内容相等。

可空数组只在实际解引用时才可能触发空指针完成。若 `digits(@N.Nullable int[] values)` 只返回 `7`，即使入参为 null 也正常返回，PERS 保留 `values: number[]?`，R 为 `7`，没有环境、动作或异常。不能把入口绑定数组本身当成长度读取；依据是 SE-01、RA-11 和 PERS-01。

**选择后累加。** 初值为 3，以 `first` 在 `{2}`、`{4, 4}` 两个局部数组之间选一个，再用原生增强 for 累加，分别返回 5、11。把条件取反并交换两臂，完整 PERS 不变。若第一臂改为长为 2 的零初始化数组，写入第零项为 7，第二臂改为空，且每项累加 `value + 2`，则分别返回 `3 + (7 + 2) + (0 + 2) = 14`、`3`。偏移只按实际选中数组的项数计算；局部数组未逃逸，不发布 S。

**选择后的长度、写入与异常。** 若两臂的长度为 1 和 2，长度由实际选中的引用决定；把引用相等的两个操作数换边不改变判定。两个局部数组原值分别为 2 和 4 时，把选中数组的第零项写成 9，再把两份第零项分别放在十位和个位，选第一份得 94，选第二份得 29。若第二份为空，只在选到它时写入越界，捕获后返回 8；选第一份时写入成功、读回 9。局部数组没有逃逸，两种情况都不发布 S。

**由已取得值决定的索引。** `first ? 0 : 1` 的两个可能值都在长度 2 的数组内，不产生越界异常。在 `{2, 7}` 中分别读 2、7；若改用零初始化并将第零项写为 5，则分别读 5、0，不能把一个槽位的写入传播到另一个槽位。

## 条件选中的数组保留各自的形状和身份

设 small 是 `{2}`，large 是 `{3, 4}`，源码按 shortSide 选中其中一个数组。长度分别为 1 和 2；读取下标 0 分别得到 2 和 3。若下标也由同一个已取得条件决定，在 shortSide 为真时取 0、否则取 1，两条实际路径都不越界，结果分别是 2 和 4。不能将下标与接收数组的分支交叉组合。

写 `selected[0] = 6` 只改变实际选中的数组，并通过它原有的别名可见；写 `selected[1] = 9` 在短数组路径先抛出越界，一次成功写都没有。读取同一下标时，匹配的处理器也只接住短数组路径的异常。数组引用相等比较的是对象身份，不能用形状或元素值替代。

**给数组元素写值的两种执行顺序。** 依照 [JLS §15.26.1](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.26.1)，简单赋值先取得数组表达式、再算下标、再算右值；任一表达式先抛出时，之后的不执行。直到右值成功，才检查下标是否越界并写入。因而数组分配失败或下标表达式除零时，不取得右侧时钟；下标只是越界时，简单赋值已真正读取时钟。 [§15.26.2](https://docs.oracle.com/javase/specs/jls/se25/html/jls-15.html#jls-15.26.2) 的复合赋值必须先读取旧槽，其越界会挡住右值。若右值先抛出，数组中的旧值保持不变。这里的数组都是局部对象，写入不发布成 S；真正发生的环境读取仍属于 E。

**有限的局部数组允许用已取得的整数选择槽。** 已知一个局部数组有两个槽时，未知下标写入只可能影响被它选中的那一格，其余格保持原值；别名仍看见这次写入。越界只进入真正的异常路径，不能先写入或悄悄截成机器位宽。在空数组上，任何下标都会越界，但已成功求值的右侧仍照常留下 E。这里不为入口借入数组发明新的动态 S 目标格式。

**已经取得的两个候选下标不需要枚举整张数组。** 对长度 1,000,001 的局部数组，若 `flag` 只选择位置 5 或 1,000,000，只修改那两个许可位置之一，不改变其余槽的默认值。若其中一臂选择恰好等于长度的下标，只在那一臂发生越界。若下标来自一个有条件的时钟读取，复用已取得的条件和下标，不重复执行该读取。

**复合赋值也只取得一次地址。** `data[choose()] += amount()` 先取得 data 与 choose() 的结果，再读原槽，随后取得 amount() 并写回原槽。choose() 内的时钟只发生一次；若选中的槽越界，amount() 内的时钟不发生。数组表达式倒在分配处时，下标和右值都不求值。用普通局部变量暂存地址的同义程序，不会多出业务观察；临时名字不得覆盖真实的源码变量。

**宽类型不能隐式变成数组元素。** 把十位改成声明为 `Object` 的入参 `raw` 后，`new int[]{raw, 7}` 不能编译。不能因为某次调用传来整数盒子就接受这份源码；在类型准入拒绝，不生成 PERS。
