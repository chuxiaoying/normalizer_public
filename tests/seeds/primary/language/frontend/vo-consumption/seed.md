# VO 消费

**测试意图分类**　语言-前端场景-VO 消费

一次渲染取卡片数量时，只读当前页面实例的就绪标志和数量，得到本次要显示的值。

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

[旧种子的原程序与预处理对照](../../../../topics/language-entries/frontend-vo-consumption-vue.md)。本主例选取的正式入口是 `src/OrderView.ts#cardUnits`。

[OrderView.ts](original/src/OrderView.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/OrderView.ts#cardUnits
  returns: number
P:
  parameters: {}
E:
  draft:
    kind: state
    source: src/OrderView.ts#draft
    fields:
      units: number
      ready: bool
R: CASE WHEN draft.ready THEN draft.units ELSE 0 END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
