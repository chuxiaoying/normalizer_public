# 元组槽位与解构

**测试意图分类**　语言-TypeScript-元组槽位与解构

按回执中的固定位置读取错误和可选记录，成功时返回剩余槽位的数量。

## 原程序

```typescript
type Reply = { ok: boolean }
type Receipt = [error: string | undefined, result?: Reply, ...trace: string[]]

function receipt(failed: boolean, detailed: boolean): Receipt {
    if (failed) return ["offline"]
    if (detailed) return [undefined, { ok: true }, "sent", "ack"]
    return [undefined, { ok: true }]
}

export function traceCount(failed: boolean, detailed: boolean): number {
    const [error, result, ...trace] = receipt(failed, detailed)
    return error === undefined && result?.ok ? trace.length : 0
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/collections/typescript-tuple-slots.md)。本主例选取的正式入口是 `src/receipt.ts#traceCount`。

[receipt.ts](original/src/receipt.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/receipt.ts#traceCount
  returns: number
P:
  parameters:
    failed:
      position: 0
      type: bool
    detailed:
      position: 1
      type: bool
R: |-
  CASE
    WHEN detailed == (detailed AND failed) THEN 0
    ELSE 2
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
