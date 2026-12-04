# 取小值：同一总序下，四种比较写法归到同一个 CASE

当前主用例见[全序取小取大](../../primary/kernel/canonical-form/ordered-min-max/seed.yaml)。本页保留原例及派生场景的来源。

## 设计意图

**测试意图分类**　内核-统一定形-全序取小取大

检验同一总序中的取小／取大对换条件与分支后保持唯一代表，并覆盖小于、等于、大于。把取小改取大或改变并列语义不属于等价。

## 输入原始代码

额度和账单金额都是已取得的入口整数。只退其中较小的值；当两值相等时，取哪一边不改变返回值。

```java
class CanonicalQuota {
    static int smaller(int quota, int total) {
        if (total <= quota) return total;
        return quota;
    }
}
```

## AI 预处理结果

**原样通过。** 不改判断条件或分支次序，不提前选择哪边更小。

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalQuota.java#CanonicalQuota.smaller, returns: number }
P:
  parameters:
    quota: { position: 0, type: number }
    total: { position: 1, type: number }
R: |-
  CASE
    WHEN quota > total THEN total
    ELSE quota
  END
```

两个结果臂都是比较的原值，且合同保证全序。相等处值不可区分，因此可以分别构造两个严格候选：`WHEN quota < total THEN quota ELSE total`、`WHEN quota > total THEN total ELSE quota`。操作数定向后都以 `quota` 为左端，两式同成本，按[完整 CASE 的结构键](../../../../design/chapters/08-统一定形.md#cf-04-完整二分-case)选 `>`。取大值也选 `>`，但两臂反过来：`WHEN quota > total THEN quota ELSE total`。例如 `quota=3, total=10` 时，两种业务分别返回 3 和 10。此规则不推及 NaN、未知类型、不同返回臂或会重新执行的调用。


同一选择也适用于解析器明确交付为有限、精确业务数值的直接入口参数。派生验收用 Java 的 `double` 声明进入这一业务值域：`quota < total ? quota : total`、`quota <= total ? quota : total` 和 `total <= quota ? total : quota` 归到上面同一个严格 CASE。例如输入 `quota=1.25, total=2.5` 返回 `1.25`；交换两值仍返回 `1.25`；两者均为 `1.25` 时条件严格与否不改变返回。它不声明 JVM 二进制浮点的 NaN、无穷大或有符号零语义，也不把未取得的字段或回执当成全域可读。

### 取值范围与结构排序

普通文本不是数值。即使字段是数值，也要先证明本次合法取得，才可以比较两个取小值写法是否等价。

结构排序遵循[统一定形的结构键](../../../../design/chapters/08-统一定形.md#cf-02-共享结构与顺序)。回执字段路径与裸回执标量的来源种类不同，不能相互冒充。标量参数也不会被纯调用中更早出现的内部空集合载体冒充。只给已取得的表达式定形，不调整 S 的次序。

**相等父域对照**　若外层已证明两个有限业务数值 `quota == total`，在该臂分别写 `quota < total ? quota : total` 和 `quota > total ? total : quota`。两份局部结果都先建立相同的严格候选，按实际父域化简后选择 `quota`，而不是因提前折叠原守卫而分别留下两个名称。其它域仍按各自条件执行。

**整数阈值对照**　精确整数 `x` 上，`x >= 0 ? x : 0` 与 `x > -1 ? x : 0` 在正域取 x、负域取零、相等点两臂都为零，均按返回臂识别取大值。两者的 R 都是 `CASE WHEN x > 0 THEN x ELSE 0 END`。若 x 可为小数，`x = -0.5` 区分两源式，不能共用这份预期。

## 数学诊断不改变多臂定形结果

派生一个精确十进制分档：`ratio` 等于 1.25 返回 7，等于 3.5 返回 5，其他输入返回 1。输入只有一个数值参数，不引入观察或动作。PERS 保留两个点值与缺省臂。对同一正式 CLI 入口分别关闭、开启数学诊断；开启时用 `NORMALIZER_MATH_PROFILE_LOG` 指定独立日志，并用 `NORMALIZER_MATH_PROFILE_SLOW_MS=0` 排除慢事件阈值的影响。

日志须包含 `math.casewhen.group` 分组事件，并有至少一次实际重写减小表达式规模；日志记录输入和输出规模、耗时、剩余预算与跳过原因，但不要求某个计时值。两次完整 PERS 必须字节一致，诊断不能改写业务结果或混进产物。
