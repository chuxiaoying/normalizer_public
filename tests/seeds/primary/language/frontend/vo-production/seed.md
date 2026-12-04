# VO 生产

**测试意图分类**　语言-前端场景-VO 生产

一次页面事件先从当前数量算出新数量，再把同一份草稿标成就绪。两次写入按发生顺序可见。

## 原程序

[第九章的页面原例](../../../../../../design/chapters/09-场景归一.md)。

```vue
<template>
  <button @click="addOne">加一件</button>
  <OrderCard id="summary" :units="draft.ready ? draft.units : 0" />
</template>

<script setup lang="ts">
import { reactive } from "vue";

const draft = reactive({ units: 0, ready: false });

function addOne(): void {
    draft.units += 1;
    draft.ready = true;
}
</script>
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/language-entries/frontend-vo-production-vue.md)。本主例选取的正式入口是 `src/OrderPage.ts#addOne`。

[OrderPage.ts](original/src/OrderPage.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/OrderPage.ts#addOne
  returns: void
P:
  parameters: {}
E:
  draft:
    kind: state
    source: src/OrderPage.ts#draft
    fields:
      ready: bool
      units: number
S:
  - write:
      target: draft.units
      value: 1 + draft.units
  - write:
      target: draft.ready
      value: true
R: void
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
