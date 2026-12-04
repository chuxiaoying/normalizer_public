# unknown 的类型收窄

**测试意图分类**　语言-TypeScript-unknown 的类型收窄

只有实际的类型判断证明输入是文本，才能沿成功路径按文本返回；另一条路径保留类型错误。

## 原程序

```typescript
export function read(value: unknown): string {
    if (typeof value !== "string") throw new TypeError("Expected text");
    return value;
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/language-entries/typescript-function.md)。本主例选取的正式入口是 `src/value.ts#read`。

[value.ts](original/src/value.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/value.ts#read
  returns: text
P:
  parameters:
    value:
      position: 0
      type: unknown
R: value
throws:
  - type: TypeError
    when: '"string" != typeof(value)'
    payload: '"Expected text"'
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
