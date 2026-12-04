# 工程内导入绑定

**测试意图分类**　语言-TypeScript-工程内导入绑定

入口调用通过相对导入取得的函数，返回式应来自目标模块里实际导出的实现。

## 原程序

```ts
import { plusOne } from "./helper.js";
export function run(value: number): number { return plusOne(value); }
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/language-entries/typescript-project-import.md)。本主例选取的正式入口是 `src/main.ts#run`。

[helper.ts](original/src/helper.ts)

[main.ts](original/src/main.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/main.ts#run
  returns: number
P:
  parameters:
    value:
      position: 0
      type: number
R: value + 1
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
