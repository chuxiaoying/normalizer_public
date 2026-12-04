# Hello World：恒等加法折叠

## 设计意图

**测试意图分类**　内核-数学化简-常量与恒等项折叠

区分一个恒定子式与未知输入。加零、已知两端应先化成确定结果；改变常量或把一端换成参数时，不许继续复用原常量答案。

## 输入原始代码

入口把输入加上零后返回。这个案例只观察普通数学恒等式的化简。

```java
class Constant {
    static int normalize(int value) {
        return value + 0;
    }
}
```

## AI 预处理结果

**原样通过。** 代码是 Java 原生表达式，化简交给 normalizer 内核。

## 归一化最终结果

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
