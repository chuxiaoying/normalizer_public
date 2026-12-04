# 标准库名称的绑定

**测试意图分类**　语言-TypeScript-标准库名称的绑定

通过官方命名空间调用文本清理操作，返回式才能采用标准库定义的语义。

## 原程序

```ts
import * as N from "@normalizer/stdlib";

export function normalized(raw: string | null, fallback: string): string {
  return N.defaultIfBlank(N.trim(raw), fallback);
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/language-entries/typescript-standard-binding.md)。本主例选取的正式入口是 `src/labels.ts#normalized`。

[labels.ts](original/src/labels.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/labels.ts#normalized
  returns: text
P:
  parameters:
    raw:
      position: 0
      type: text?
    fallback:
      position: 1
      type: text
R: N.defaultIfBlank(N.trim(raw), fallback)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
