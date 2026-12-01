# Hello World：循环中的 continue、break 与循环后汇合

## 设计意图

区分跳过当前迭代、退出整个循环和方法返回。退出后的汇合读取只看到真正执行过的迭代；原生跳转必须实际执行，不能当无操作或改写成不保留前缀的集合操作。

## 输入原始代码

循环跳过前两个索引，遇到大于四的索引提前终止，其余索引累加。

```java
class BreakContinue {
    static int sum(int limit) {
        int total = 0;
        for (int i = 0; i < limit; i++) {
            if (i < 2) continue;
            if (i > 4) break;
            total = total + i;
        }
        return total;
    }
}
```

## AI 预处理结果

**原样通过。** `i` 每轮递增一次；即使 `limit` 未知，走到 `i = 5` 也确定由 `break` 退出。最多进入 6 轮，保留原生 `continue` 和 `break`，由内核沿实际路径执行。此处不把 Java 标签式跳转推断为本例的单层循环控制。

**预处理要点**：有可证明的小上界，不需要把已合规的循环交成 fold 指令；控制动作也不能被预处理粗略改成筛选。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/BreakContinue.java#BreakContinue.sum
  returns: number

P:
  parameters:
    limit: { position: 0, type: number }

R: |-
  CASE
    WHEN limit < 3 THEN 0
    WHEN limit == 3 THEN 2
    WHEN limit == 4 THEN 5
    ELSE 9
  END
```

**PERS 验收要点**：循环化简必须保留控制动作对已提交前缀的影响，不能只看最终遍历集合，也不能把 break 后的元素算进结果。

若保留跳过 `i < 2`，并把停止条件改为 `i > 1`，第一个可尝试的候选 2 已越过停止界。任何输入都不向初始总数添加元素，R 恒为 0。

将跳过条件写成 `i == 0 || i == 1`、停止条件写成 `i >= 5 && i <= 5`，在从零递增的整数前缀内仍跳过 0、1，并在第一次到达 5 时停止。即使第二个停止条件在 6 时会变假，6 也不能再执行。对所有 `limit`，完整 PERS 与原例一致。

**有限前缀不等于分析器的预算。** 将上界固定为 300，索引达到 257 时在累加前退出；实际累加的是 0 到 256，完整 R 为 32896。入口没有参数、环境读取或外部动作。上界可从原生代码直接证明，保持原样交给内核；若引擎资源不够，应报告分析未完成，不截断结果，也不要求预处理改写这段合规源码。

**先异常，再进入有界循环。** 在循环前，`reject` 为真时抛出带 `"rejected"` 的异常；为假时，计数器从 0 开始，在达到 `limit` 或第一项之后停止。正常结果在 `limit > 0` 时为 1，否则为 0；异常路径不执行循环，也不把异常当作正常返回。

**初值求值也先于条件。** 用 `int total = 6 / divisor` 初始化，再执行上界为 3、`i >= 1` 时退出的循环。正常路径只累加一次，R 为 `1 + QUOTIENT(6, divisor)`；除数为零时，保留 `divisor == 0` 下的 `java.lang.ArithmeticException`。若除数写成 `divisor - divisor`，所有输入都在初始化处抛出，没有正常 R，也不读取循环条件。两例都不读环境、不产生对外动作，不能把循环前的异常转成条件求值失败。
