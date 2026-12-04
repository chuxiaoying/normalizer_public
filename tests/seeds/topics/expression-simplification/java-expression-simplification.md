# 表达式化简

当前主用例见[表达式化简](../../primary/kernel/mathematical-simplification/joint-expression-simplification/seed.yaml)。本页保留原例及派生场景的来源。

## 设计意图

**测试意图分类**　内核-数学化简-表达式化简

以返回式为观察对象，组合常量折叠、算术抵消、布尔化简和路径上已知的约束，检验子式化简后能否继续化简整个返回式。

检验同一个计算在算术抵消、等式联立和布尔条件改写后的唯一结果。改变括号或交换纯运算不改变结果；改变约束覆盖范围或参与计算的参数必须留下可观察区别。

## 输入原始代码

入口按两个整数的和与差决定是否返回基础值。原方法接收三个 Java `int` 和一个布尔开关。理想 PERS 用同一业务数值域推导其返回规则。

```java
class Adjustment {
    static int adjust(int base, int x, int y, boolean preferred) {
        long sum = (long) x + y;
        long difference = (long) x - y;
        boolean eligible = sum <= 10 && sum >= 10 && difference == 2;

        if ((eligible && preferred) || (eligible && !preferred)) {
            return (base + x) - x;
        }
        return 0;
    }
}
```

## AI 预处理结果

**原样通过。** 整数运算和分支都由 Java 语法直接表达，上面的代码直接进入 Normalizer。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Adjustment.java#Adjustment.adjust
  returns: number

P:
  parameters:
    base:
      position: 0
      type: number
    x:
      position: 1
      type: number
    y:
      position: 2
      type: number
    preferred:
      position: 3
      type: bool

R: |-
  CASE
    WHEN x == 6 AND y == 4 THEN base
    ELSE 0
  END
```

1. **联立约束。** 和的上下界相同，所以 `x + y = 10`。与 `x − y = 2` 相加得到 `2x = 12`，回代得 `y = 4`。反过来，`(6, 4)` 满足全部约束，是唯一解。
2. **布尔代数。** 从两个分支条件中提出 `eligible`，剩下的 `preferred || !preferred` 恒为真。因此是否命中只取决于 `(x, y)`，开关仍按入口签名列在 P 中。
3. **普通算术。** 命中时，`(base + x) - x` 抵消为 `base`。在业务 number 域中，加减互为逆运算，对任意大小的 base 都成立。未命中时源码直接返回 0。

**PERS 验收要点**

- 条件不能只逐条化简，还应联立求解，直接揭示决定返回值的最小约束。
- 完整调用接口与实际业务依赖各有职责：P 保留入口签名，R、S 与 throws 只引用真正影响结果的输入。

### 先证明同项，再合并系数

已取得的精确整数 `x` 上，`2 * x + (-1) * x` 归为 `x`，`2 * x + (-2) * x` 归为 `0`。三次相加可以收成 `x * 3`。若底项是 `x + y`，就先把 `y + x` 按同一结构定形，再合系数；同类项抵消后，唯一无关的加数 `base` 仍在。不通过同名的系数把不同入参合并，也不删掉源码原本需要发生的值取得。

两个不同输入的系数恰好相反时，可以先隔离**差**，再在整数域比较。设 `d = x - y`：`2 * d == 0` 等价于 `x == y`，`2 * d == 6` 等价于 `x == y + 3`，`2 * d == 3` 无整数解。对于不等式，`2 * d < 3` 得 `x < y + 2`，`2 * d >= 3` 得 `x > y + 1`；除以负数还要反转方向。对照 `2*x - 3*y == 0` 不是同一个差，不能改成 `x == y`。依据是 [MA-02 等式与边界](../../../../design/chapters/03-数学化简.md#ma-02-等式与边界)，不是根据源码长相猜结果。

**同一个差值的分区必须闭合。** 记 `d = x - y`。先用 `2*d < -1` 返回 7，再用 `-2*d <= 1` 返回 9，两臂实际覆盖 `d <= -1` 和 `d >= 0`，因此末尾的抛错不可达，与直接用 `x < y` 二分的 PERS 相同。如果第二个比较也采用 `< -1`，余下恰好 `d == 0`，须保留 `x == y` 上的异常，不凭空补正常结果。两条边界若分别留下 `d <= 2` 与 `d >= 4`，异常正好在 `x == y + 3`，不是把 x 或 y 单独定成常量。

## 常量与恒等项折叠

区分一个恒定子式与未知输入。加零、已知两端应先化成确定结果；改变常量或把一端换成参数时，不许继续复用原常量答案。

### 输入原始代码

入口把输入加上零后返回。这个案例只观察普通数学恒等式的化简。

```java
class Constant {
    static int normalize(int value) {
        return value + 0;
    }
}
```

### AI 预处理结果

**原样通过。** 代码是 Java 原生表达式，化简交给 normalizer 内核。

### 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Constant.java#Constant.normalize
  returns: number

P:
  parameters:
    value:
      position: 0
      type: number

R: value
```

**预处理要点**：预处理不替代内核做可计算的数学化简，能由工程处理的表达式保留原状。

**PERS 验收要点**：归一化结果只保留业务有效关系，消除恒等项以建立唯一、可断言的表达式形式。

**常量比较先折叠，未知值的约束继续保留。** 对整数入口，`(2 < 3) && value > 4 && value < 6` 与 `(2 > 3) || (value > 4 && value < 6)` 都只在 value 为 5 时成立。两份原生源码的入口返回 bool，完整 R 均为 `value == 5`，P 仍保留原整数参数，没有 E、S 或异常。不能把已折叠的常量比较当成另一个未知 subject，也不能因删除常量条件而丢掉对输入的上下界。这里依赖整数域；若 value 可取小数，4.5 和 5.5 也满足上下界，不能归成等于 5。

## 布尔条件化简

对照完全互补的分支与仅看起来相反的两个输入。总谓词的冗余开关可消去；改阈值或把反面换成不同输入后应留下新条件。

### 输入原始代码

入口接收一个分数和一个偏好开关。业务条件要求分数达到 60，偏好开关只出现在两个互补分支中。

```java
class Eligibility {
    static boolean eligible(int score, boolean preferred) {
        boolean active = score >= 60;
        return (active && preferred) || (active && !preferred);
    }
}
```

### AI 预处理结果

**原样通过。** 代码只使用 Java 原生布尔运算和比较，没有外部库、循环或语言扩展。Normalizer 直接接收这段 Java。

**预处理要点**：布尔恒等式属于内核表达式化简职责，AI 不预先替内核计算业务答案。

### 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Eligibility.java#Eligibility.eligible
  returns: bool

P:
  parameters:
    score:
      position: 0
      type: number
    preferred:
      position: 1
      type: bool

R: score > 59
```

`(active && preferred) || (active && !preferred)` 中，`preferred || !preferred` 恒为真，结果只保留 `active`。`preferred` 仍然是完整入口参数，因此保留在 P 中。

另一个验收对照：`(score == 1 || score == 2) && preferred && score != 3` 可以去掉 `score != 3`，因为两个可行值都不是 3，`preferred` 则必须保留。若排除的是 2，就必须失去值 2 的分支，简化成 `preferred AND score == 1`；不能删除这个排除条件后返回原并集。

两端已取得具体整数时，先实际执行比较。`3 <= 3` 和 `-4 < -3` 为真；把前者改成 `3 < 3` 就为假，把等式的右端从 3 改为 4 也为假。这个验收保持入口签名，不能因结果已确定就删掉未用到的参数。

**PERS 验收要点**

- 布尔化简应消除对结果没有影响的输入依赖，同时保留完整入口签名。
- expected 应表达真正决定业务结果的最小条件，不能把源码中的冗余控制流原样带入 PERS。
