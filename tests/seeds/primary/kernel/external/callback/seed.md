# 回调登记与执行

**测试意图分类**　内核-环境观察与外部调用-回调登记与执行

登记监听器和实际派发分属两个时点，只有派发发生后才有通知。

## 原程序

```typescript
declare const audit: { registered(): void }
declare const notices: { notify(): void }

export function handle(deliver: boolean): void {
    let pending: (() => string) | undefined
    function listen(callback: () => string) {
        pending = callback
        audit.registered()
    }
    listen(() => { notices.notify(); return "callback-only" })
    if (deliver) pending!()
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/external-boundaries/frontend-deferred-listener.md)。本主例选取的正式入口是 `src/handler.ts#handle`。

[handler.ts](original/src/handler.ts)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/handler.ts#handle
  returns: void
P:
  parameters:
    deliver:
      position: 0
      type: bool
S:
  - call:
      external: src/handler.ts#audit.registered
      args: []
      returns: void
      result: $e_0
  - call:
      external: src/handler.ts#notices.notify
      args: []
      returns: void
      result: $e_1
      when: deliver
R: void
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
