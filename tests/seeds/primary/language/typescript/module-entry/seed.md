# 模块导出入口

**测试意图分类**　语言-TypeScript-模块导出入口

从指定模块导出的函数进入，按声明位置接收两个参数并返回和。

## 原程序

```javascript
/** @param {number} value @param {number} base @returns {number} */
export function total(value, base) { return value + base; }
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/language-entries/javascript-module.md)。本主例选取的正式入口是 `src/total.ts#total`。

[total.ts](original/src/total.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/total.ts#total
  returns: number
P:
  parameters:
    value:
      position: 0
      type: number
    base:
      position: 1
      type: number
R: base + value
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
