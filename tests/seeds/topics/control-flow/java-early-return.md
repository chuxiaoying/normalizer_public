# Hello World：早返回收束

## 设计意图

检验前置 guard 提前完成后不继续执行后面的分支。若两个条件重叠，先返回者优先；仅在同一有效域内才可合并相同返回。

## 输入原始代码

入口根据开关在 fallback 和主值之间选择，两个出口都正常完成。

```java
class Early {
    static int choose(boolean useFallback, int value, int fallback) {
        if (useFallback) return fallback;
        return value;
    }
}
```

## AI 预处理结果

**原样通过。** 早返回是已有原生控制流，未走到的语句不被提前执行。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Early.java#Early.choose
  returns: number

P:
  parameters:
    useFallback:
      position: 0
      type: bool
    value:
      position: 1
      type: number
    fallback:
      position: 2
      type: number

R: CASE WHEN useFallback THEN fallback ELSE value END
```

**预处理要点**：工程能理解的有限控制流继续由工程归一化，AI 不把普通 Java 翻译成扩展语法。

**PERS 验收要点**：多出口正常路径统一为一个结果表达式，同时保留选择顺序。

## 节点诊断保留两条路径，且不改变业务结果

把原例的早返回值先保存为块内局部变量再返回，完整 PERS 与原例相同。用同一个正式 CLI 入口分别关闭、开启性能日志；开启时指定独立的 `NORMALIZER_PROFILE_LOG`、选择 `NORMALIZER_DEBUG_CATEGORIES=kernel_execution.node`，并设置 `NORMALIZER_DEBUG_MAX_EVENTS=32`。节点日志记录 `schema=normalizer.profile/1` 连续编号的事件，必须能看到早返回的路径 `useFallback` 和继续执行的路径 `NOT (useFallback)`，而不只是一条入口 `true` 路径。事件不混入 PERS，两次 PERS 原始字节必须相同。

## 相同返回值仍保留有条件发生的调用

额度先按 `urgent ? first : second` 取得，再与 `limit` 比较。相等时调用已声明的发布端口一次并提前返回 5；不等时直接返回 5。端口的布尔回执不影响返回值，也没有声明失败。按照 PERS-02、PERS-03，`R` 可以统一为 5，但调用不能随返回值合并而消失。`S` 保留一次调用，其条件按同一公开值表达式规则写成 `limit == CASE WHEN urgent THEN first ELSE second END`；条件不成立的路径没有调用，不能提前读取其回执。原生条件、局部赋值和早返回均原样交付。
