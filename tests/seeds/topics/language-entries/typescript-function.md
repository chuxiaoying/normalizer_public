# TypeScript：unknown 按源码类型判断收窄

## 设计意图

验收宽类型入参在运行时检查后只在成功路径收窄，并保留失败路径及其异常载荷。依据见[符号执行](../../../../design/chapters/01-符号执行.md#se-03-宽类型值按源码语义执行)。

## 输入原始代码

```typescript
export function read(value: unknown): string {
    if (typeof value !== "string") throw new TypeError("Expected text");
    return value;
}
```

## AI 预处理结果

原样交付。这个入口包含检查和失败，不能把 `value` 改成 `string` 或把检查挪到入口之外。

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/value.ts#read, returns: text }
P:
  parameters:
    value: { position: 0, type: unknown }
R: value
throws:
  - type: TypeError
    when: '"string" != typeof(value)'
    payload: '"Expected text"'
```

`R` 仅在正常完成路径成立：检查命中时，返回收窄为文本的原值。非文本路径保留 `TypeError` 和原消息，不产生正常返回。不访问环境、不产生外部动作。若删掉检查并直接从这个声明返回 `string` 的入口返回 `value`，应在 TypeScript 类型检查时报错；原因是返回类型不匹配，而不是参数声明了 `unknown`。

**宽类型交付对照。** 若在同一模块加入 `type Payload = unknown`，只把形参的注解换成 `Payload`，原检查、返回和 `TypeError` 均未改变，完整 PERS 相同。把注解换为 `any` 则在入口静态拒绝，不生成 PERS；若把原检查换成 `return value as string`，断言本身不执行校验，不能保留原结果与异常，因而不是等价预处理。

**不解释宽类型值。** 若入口的返回声明也为 `unknown`，直接返回入参不需要收窄。若入口原样抛出它，异常载荷仍是同一入参，不制造异常类型或包装对象；失败路径不再产生正常返回。

**未使用的宽参数仍是参数。** 若同一入口声明为 `read(value: unknown): number`，函数体只返回 `7`，无需检查或解释 `value`。完整 PERS 保留 `value` 的原位置和 `unknown` 类型，R 为 `7`，没有 E、S 或异常；不因为结果不依赖该参数而删掉它。依据是 SE-03 与 PERS-01。

**先查类型，再按模式返回。** [第四章的 `handleOrder`](../../../../design/chapters/04-AI救赎.md#ai-04-强类型准入)原样交付。先验证 `value` 是文本，再用严格相等区分 `mode`。R 只覆盖正常完成域：`mode` 是 `"delivery"` 或 `"pickup"`，任一个等式都能区分两种前缀。按[完整二分 CASE 的结构键](../../../../design/chapters/08-统一定形.md#cf-04-完整二分-case)，同成本时 `"delivery"` 在前，R 写成 `CASE WHEN mode == "delivery" THEN "送达：" + value ELSE "门店：" + value END`。互换源码中两个互斥分支不改变完整 PERS。不合类型的 `value` 与不支持的 `mode` 各保留原来的 `Error` 消息；只有文本检查通过后，第二个错误才可能发生。

严格比较 `value === "ready"` 也给出该路径上的实际文本值：如果此时返回原来的 `value`，R 就是 `"ready"`。其余路径照常走原来的失败分支，不能因为声明是 `unknown` 而对入参做字符串转换。

**失败消息也可以来自已检查的输入。** 在最初的 `read` 示例中增加 `reason: string`，把固定消息换成 `new TypeError(reason + "!")`。正常路径仍返回收窄后的 `value`；类型检查不通过时，载荷是实际文本表达式 `reason + "!"`。消息不由入口类型检查预先计算，也不改变失败条件。

**文本相等的完成顺序**　严格文本比较同样先求左操作数再求右操作数。若左侧文本函数在部分路径抛错，右侧用来取得文本的时钟动作仅在左侧完成后记录。若换成先读取时钟再调用可能失败的文本函数，先前的环境观察保留。即使正常完成时两个文本相同、R 恒真，也不能擦掉求值产生的 E 或异常。

使用同一显式类型的独立入口验证载体容量边界：小输入按源码产生完整结果，已取得源码超过支持容量须报告容量中止，不能返回截断结果。
