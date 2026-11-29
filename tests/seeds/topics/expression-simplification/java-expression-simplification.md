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

### 从算术结果和判断结果分别派生

[Algebra.value 的返回值用例](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value)和 [Algebra.holds 的判断用例](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds)都从原生 Java 静态函数进入。每个变体保留自己的源码、实际参数和完整 PERS。原生算术、判断与三元分支可以直接交给内核。

**返回值原例。** 第一项和第二项各扣了同一笔 `2 * y`，两者相减后只依赖 x。P 仍保留 x 和 y。[源码和完整断言](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value/original)

```diff
- (12 * x - 2 * y) - (9 * x - 2 * y)
+ x * 3
```

**判断原例。** 平方差展开后两侧都有 `y * y`，剩下的判断是负的 676 是否小于零。它在整个业务整数域都成立。[源码和完整断言](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/original)

```diff
- (y + 26) * (y - 26) < y * y
+ true
```

| 把哪一处变难 | 如何独立推导预期 |
| --- | --- |
| 高次乘积、公共因子与抵消 | 在精确整数环中展开并归并同次项。例如平方和乘积减去两个平方，可逐项验证是否恒为零。换一个乘数，剩下的项必须保留。 |
| 未知数多于独立方程 | 自由变量可以保留。若两个约束相减得到 `2*y = -1`，仍能判整组无整数解。 |
| 多个平方项同时约束一个判断 | 正系数平方和为零意味着每个平方项都为零。乘积的平方为零，则至少一个因子为零。 |
| 联立方程、布尔选择和首命中叠加 | 在命中臂回代整数解，再算该臂的业务值。只有当它和另一臂确实同值时才消去判断，其他分支仍按自己的输入取值。 |

**规模变体。** [十二元联立](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/system-12)从十二个独立整数等式做可逆行变换，唯一解必须全部找回。[十二次二项式](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value/binomial-12)把乘积减去按二项式系数写出的同一多项式，结果应为零。

**只改一个整数的对照。** 两个条件都能单独成立。把第二个条件代回第一个，[和为 1](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/coupled-indivisible)要求 `2*x == -1`，整个判断化为 false。[和为 2](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/coupled-divisible)时 `x = -1, y = 2, z = 0` 就能成立，`y`、`z` 仍可取其他满足该和的值。

[自由变量的奇偶冲突](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/conflicting-free-parity)更进一步。第一行要求 `y + z` 为偶数，第二行要求同一个和为奇数。每一行都存在整数解，两行却没有共同整数解。

### 一个边界如何改变答案

| 原生 Java 的判断 | 归一化后还剩什么 |
| --- | --- |
| 已知 `paid >= due`、`fee >= 0`，再要求 `paid + fee < due` | 不可能成立。[严格边界](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-fee-strict) |
| 把同一个 `<` 改成 `<=` | 恰好剩下 `paid == due` 和 `fee == 0`。[等号边界](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-fee-closed) |
| 在 `x <= y && y <= z` 后加上 `x <= z` 或 `x < z` | 前者由已有两项推出，后者排除了三者相等，必须保留。[可以删除](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-transitive-bound) · [必须保留](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-nonredundant-bound) |
| `x*x + y*y >= 2*x*y` 与 `x*x + y*y > 2*x*y` | 两侧相减得到 `(x-y)²`。前者恒真，后者恰好是 `x != y`。把交叉项系数改为 3 后，取 `(1,1)` 和 `(1,0)` 会得到不同的大小关系。[严格比较](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-square-strict) · [变号对照](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-indefinite-neighbor) |

二次式变体以 `a*x*x + b*x*y + c*y*y` 为输入。独立推导时，若 `a > 0` 且 `4ac-b² > 0`，它只在原点取零；同时反转三个系数会反转符号，零点不动。当判别式恰在边界时，要保留整条可能取零的直线。[两变量同时为零](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/quadratic-sign-m1-m1-m1-eq) · [差的平方](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-square-weak) · [三元平方和](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-three-mixed-squares)

布尔守卫也可以直接用赋值检验。只要 `(p AND r) OR (q AND g)` 为真，`p OR q` 就已经成立。只有在值已经取得时才能删除冗余判断；若源程序先做了可能除零的运算，即使正常返回值恒假，异常仍需保留。[布尔守卫](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-positive-boolean-absorption) · [除零路径](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/laws-read-before-false)

### 整数根之间有没有业务输入

给定整数件数 `x`，`x * (x - 1) < 0` 要求它严格落在 0 和 1 之间，所以返回 false。把 1 改成 2，唯一能通过的是 1。把件数改成允许小数的数值，0.5 就能通过原判断。[相邻根](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-consecutive-empty) · [隔开一个整数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-one-interior-point) · [小数对照](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-fractional-domain-control)

| 改变哪一个前提 | 应当留下什么 |
| --- | --- |
| `(x - 2)² * (x + 4) < 0` 改为 `<= 0` | 偶数重根 2 两侧都不翻号。严格比较只留下 `x < -4`；允许相等时还要接纳 -4 和孤立的 2。[严格](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-multiple-root-and-crossing) · [含等号](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-multiple-root-admitted) |
| `(x² - 2) * (x² - 6) < 0` 改写成展开式 | 正好接纳 -2、2。四个实数根都不是整数，两侧无界的区间也要算进去。[乘积](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-two-irrational-gaps) · [展开式](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-horner-equivalent) |
| 令 `u = 2*x + 3*y`，再把 `u*(u-1)` 展开 | 两个变量只通过同一个整数影响结论。展开后也没有落在 0 和 1 之间的解。另加独立的 `y` 时必须保留它的影响。[展开后的组合](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-expanded-projection-gap) · [独立输入对照](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-independent-input-neighbor) |

### 乘积的符号和几个整数共同能取到的值

| 同一个判断，改变一个条件 | 完整结论 |
| --- | --- |
| `x*y > 0`，分别已知 `x > 0` 和 `x < 0` | 前者还要求 `y > 0`，后者还要求 `y < 0`。允许 x 为零时，约去 x 会丢失解。[正因子](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-positive-product) · [负因子](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-negative-product) · [允许零](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-zero-remains-possible) |
| `(2*x+4*y+1)*(3*x+2*y) == 0`，将乘积完全展开 | 第一个因子总是奇数，只有第二个因子能为零。若在乘积之外再加上 y，就须重新解整个等式。[展开式](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-both-axes-squared) · [留有余项](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-nonzero-factor-perturbed) |
| `x²+y² == 3` 改为 `x²+y² == 5` | 不超过 3 的整数平方只有 0、1，两个相加达不到 3。换成 5，有 `1+4` 这组解，还有许多输入使它不成立。[达不到](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-no-square-sum) · [能达到](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-sign-square-sum-neighbor) |

### 多个区间中缺掉一个整数

促销开关可以放行任何订单。除此之外，若差额 `x-y` 的所有整数取值都能放行，开关也不再影响结果。若唯独缺少 16，则差额恰好为 16 的订单仍要求促销开关打开。把中间的 33 个等值条件打乱，或把差额换成直接入参，这个推理仍然成立。[完整覆盖](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/range-union-33-difference-complete) · [缺少 16](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/range-union-33-difference-hole) · [直接入参](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/range-union-33-direct-hole)

### 两种审批规则是否对每组输入都给出相同结果

三人审批，任意两人同意即可通过。写成“至少有一对同意”，或“任意一对中都有人同意”，结论恒等。如果删掉“第二人和第三人同意也可通过”这一项，两套规则恰好在第一人反对、其余两人同意时不同。若业务另有独立开关，即使两项合并也必须保留该开关。[规则等价](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/truth-table-majority-equivalence) · [只差一组输入](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/truth-table-single-input-row) · [保留独立条件](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/truth-table-keep-independent-requirement)

同一票型也可以直接返回。三人中有奇数人同意，共有四种通过组合，两个布尔不等判断就能覆盖。三人全部投同一票，则两个等值判断足够。三个输入都影响答案，少于两个二元运算无法同时连接三人。[奇数票](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/truth-table-parity-of-three) · [全体一致](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/truth-table-all-agree)

### 整数的余数能排除哪些业务输入

两笔整数的平方之和能等于 `4*k+3` 吗？任一整数除以 4 的余数为 0、1、2 或 3，平方的余数只剩 0、1。两个平方相加最多凑出余数 2。把题中的 3 改为 2，`x=y=1, k=0` 就能通过，`x=y=k=0` 却不能。两题只差 1，归一化结果分别是恒假和仍需看输入的判断。[余数 3](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-square-sum-forbidden) · [余数 2](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-square-sum-admitted)

| 改变哪一个条件 | 从输入独立推导的结论 |
| --- | --- |
| 要求 `x² = 49*k+7` | 模 7 时，x 的余数只能是 0。于是 x² 必被 49 整除，与右边余 7 矛盾。只看第一层余数会漏掉这条结论。[质数幂](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-singular-prime-lift) |
| 同时要求 x² 和 (x+1)² 除以 4 都余 1 | 两式分别有解。要求同一个 x 同时满足时，就要求相邻两数都是奇数，返回 false。[共享同一输入](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-and-incompatible) |
| 直接返回四个连续整数乘积除以 24 的余数 | 四个整数里至少有一个 3 的倍数，两个偶数中又有一个 4 的倍数。整个乘积总被 24 整除，余数恒为 0。[连续整数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value/integer-residue-factorial-value) |
| 判断 Java 的 `(8*x-3)%4 == 1`，再把右边的 1 改成 -3 | 两个右值在模 4 下同余。Java 的余数与被除数同号，因此前者恰好是 `x > 0`，后者是 `x < 1`。[正余数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-positive-fixed-residue) · [负余数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-negative-fixed-residue) |
| 同时要求 `x%4 == 1` 和 `(x-4)%4 == -3` | 第一项要求 x 为正，第二项要求 x 小于 4。在 1、2、3 中只有 1 满足，所以整个判断化成 `x == 1`。[唯一解](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-shift-singleton) · [取反](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-shift-singleton-complement) |
| 在 `4*x*x == 4*k+1` 中，把整数 x 改为允许小数，k 仍为整数 | 整数左侧总被 4 整除，右侧余 1。允许小数时，`x=0.5, k=0` 成立，`x=0, k=0` 不成立。[整数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-integral-control) · [小数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-fractional-control) |
| 将取余的固定除数改成输入 k | k 为零时保留除零异常，其余输入才有正常返回值。[可变除数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.holds/integer-residue-zero-divisor-path) |

连续两次取余也受这两个条件约束。`(x%12)%4` 可以直接取余 4，因为 12 是 4 的倍数，两次余数都保留 x 的符号。交换 12 和 4，第一次余数的绝对值已小于 4，再除以 12 会留下原值。将 12 改为 6 就不同了，取 x=7，`(7%6)%4` 等于 1，`7%4` 等于 3。换成变量除数时，正常返回上的化简仍要同时保留除数为零的异常。[内侧是倍数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value/integer-residue-nested-divides) · [外侧更大](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value/integer-residue-nested-outer-bound) · [反例](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value/integer-residue-nested-incomparable) · [可变除数](../../../e2e/cases/topics/expression-simplification/java-expression-simplification/Algebra.value/integer-residue-variable-inner-multiple)
