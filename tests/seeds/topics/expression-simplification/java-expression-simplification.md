# Hello World：算术抵消、联立约束与布尔化简

## 设计意图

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

### 普通算术的变体

沿用 `Adjustment.adjust(base, x, y, preferred)` 的参数，在方法体直接返回下列业务整数式。纯 Java 可以原样交付。这些变体检查展开后抵消、符号与数字公因子的提取，以及改变一项后的结果。

| 输入的返回式 | PERS 的 R | 为何等价 |
| --- | --- | --- |
| `(base + x) * (base - x) + x * x` | `base * base` | 交叉项互相抵消，负的平方项与最后一项相消。 |
| `base * x + base * y` | `base * (x + y)` | 两笔乘积使用同一个已取得的整数 base。 |
| `6 * x - 6 * y` | `6 * (x - y)` | 两项的系数绝对值相同，提出 6 后保留相减的方向。 |
| `base * x + y` | `y + base * x` | 第二项直接计入 y。取 base = 2、x = 0、y = 3，结果是 3，错误地提出 base 会得到 6。 |
