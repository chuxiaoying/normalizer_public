# Hello World：嵌套有限循环聚合

## 设计意图

检验两个有限循环的次数和内外层依赖。内层空、外层空和单层提前截止各自影响被执行项；不能把相依的迭代域误算成独立乘积。

## 输入原始代码

两个区间分别由 rows、columns 决定；任一为空，循环体执行零次。计数使用精确业务整数。

```java
class NestedLoop {
    static int count(int rows, int columns) {
        int total = 0;
        for (int row = 0; row < rows; row++) {
            for (int column = 0; column < columns; column++) total = total + 1;
        }
        return total;
    }
}
```

## AI 预处理结果

保留两层原生循环。内核证明矩形计数范围和常量累加的等价关系，不在预处理中提前求出归一化乘积。

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/NestedLoop.java#NestedLoop.count, returns: number }
P:
  parameters:
    rows: { position: 0, type: number }
    columns: { position: 1, type: number }
R: |-
  CASE
    WHEN columns > 0 AND rows > 0 THEN columns * rows
    ELSE 0
  END
```

例如 rows=2、columns=3 时结果为 6。变体分别改变总数的业务倍率和外层区间的上端点。

**先取得累加初值，再进入循环。** 将两层边界设为局部整数 2 和 3，初值改为 `int total = 6 / divisor`。除数非零时，先按 Java 整数除法向零截断，再执行六次累加，完整 R 为 `6 + QUOTIENT(6, divisor)`；除数为零时抛出 `java.lang.ArithmeticException`，不进入循环，异常条件为 `divisor == 0`。将除数改成 `divisor - divisor` 后，所有输入都在初始化处抛出同一异常，没有正常 R。两个变体都不读环境、不产生对外动作；不能把失败初值交给循环次数证明继续计算。

**月度盘点与缓存回收。** 枚举 31 天、64 个货位和每个货位的 16 个品类。每笔费用由统一基价 `base`、随日期和货位变化的系数 `day * (location + 1)`、品类序号 `product` 相加。基价出现 `31 * 64 * 16 = 31744` 次；其余费用合计 `465 * 2080 * 16 + 31 * 64 * 120 = 15713280`。遍历过程中即使纯数学缓存回收旧记录，也只能让表达式重算：打开性能日志，核对确实发生回收，且完整 PERS 与不开日志完全相同。

**守卫析取缓存回收。** 对八个独立输入阈值逐轮分类，依次将同一局部结果设为「阈值大于本轮序号则为 1，否则为 2」，序号从 0 到 12500。每轮最后写入的是第八个阈值的分类；之前的局部赋值不对外可见。按源码最后轮的守卫，只有 `h > 12500` 时返回 1，其他输入都返回 2；八个参数仍按入口顺序保留，不新增环境、动作或异常。以完整 PERS 对照启用和关闭性能日志，检查回收后仍得到同一个结果。
