# 会话工作台 · AI 预处理逐项 Diff

`-` 是 [原 App.vue](../frontend/src/App.vue) 的写法，`+` 是分析副本。每段只对照一个改动，不是要应用回原工程的补丁。前半是独立切片，后半是整页源码示范；后者不是分析入口。每项改动按 [AI-05](../../../../design/chapters/04-AI救赎.md#ai-05-预处理停在哪儿) 和[场景归一](../../../../design/chapters/09-场景归一.md#规则区)说明为什么必要。

## 已交付：[Bindings.ts](analysis/src/Bindings.ts)

### 1. 把 Vue ref 还原为原实例已有的状态

```diff
-const query = ref('')
-const draft = ref('')
+/** @N entryState */
+const query = { value: '' }
+/** @N entryState */
+const draft = { value: '' }
```

**为什么改：** `ref` 的容器来自 Vue。这个切片只观察 `.value` 的读写，不观察响应式调度或容器自身；用原生字段接回同一个页面实例的绑定。初值只是实例刚创建时的状态，不是用户每次输入前都为空。已有值是 E，写回是 S。工作台候选的 `account`、`data`、`activeId` 等同理；`revision`、`disposed` 也保留，因为它们会决定回执能不能覆盖已有页面。

### 2. 把两个 v-model 分成写入事件和属性取值

```diff
-<div class="search"><input v-model="query" :placeholder="page==='chats'?'搜索会话和消息':'搜索联系人'" aria-label="搜索" /></div>
-<textarea v-model="draft" :disabled="!room.canSend || busy" rows="2" aria-label="消息正文"
-          placeholder="输入消息…" @keydown="composerKey"></textarea>
+export function onSearchValueChanged(value: string): void {
+  query.value = value
+}
+/** @N componentProp Input#global-search.value */
+export function searchValue(): string {
+  return query.value
+}
+export function onDraftValueChanged(value: string): void {
+  draft.value = value
+}
+/** @N componentProp Textarea#message-composer.value */
+export function draftValue(): string {
+  return draft.value
+}
```

**为什么改：** 原模板没把写入和取值暴露成函数。生产入口从 Vue **已交付字符串**的那刻开始，P 是该字符串，而不是原始 DOM 事件；消费入口同步无参，读回同一个字段。输入法尚未提交时不调用生产入口。输入 `"  hi  "` 会原样写入，不在这里做搜索、裁剪或发消息。草稿出口只在聊天分支且会话存在时调用；未挂载不求值。上面只对照 `v-model`，不把同一标签上的 `disabled` 等其他绑定算进这一对。

### 3. 把欢迎区标题绑定提成无参出口

```diff
-<h2>{{ loading?'正在连接':'选一个会话，聊点什么' }}</h2>
+/** @N componentProp H2#welcome.textContent */
+export function welcomeTitle(): string {
+  return loading.value ? '正在连接' : '选一个会话，聊点什么'
+}
```

**为什么改：** 标题表达式原来只由模板求值；现在让它成为独立的消费入口，条件和两段文案不变。原模板先排除通讯录、再排除有会话的分支；只有走到欢迎区才调用。一个已打开的会话不会因此得到空标题，也不会执行这个函数。

## 补充切片：把宿主绑定接回原生程序

```diff
-<button ... @click="switchPage('chats')">
-<button ... @click="switchPage('contacts')">
-<input v-model="query" :placeholder="page==='chats'?'搜索会话和消息':'搜索联系人'" ... />
+export function onChatsClick(): void { switchPage('chats') }
+export function onContactsClick(): void { switchPage('contacts') }
+/** @N componentProp Input#global-search.placeholder */
+export function searchPlaceholder(): string {
+  return page.value === 'chats' ? '搜索会话和消息' : '搜索联系人'
+}
```

两个参数值来自模板中的字面量，不来自事件，不新增 P。只把 `page` 的 Vue 容器还原成原实例的 `entryState`，`switchPage(next)` 原样保留。即使当前已在通讯录，再点一次也要清空搜索和两种提示。取值函数只搬出原模板的三元式。

```diff
-<button v-if="room.group" :aria-expanded="panel" @click="panel=!panel">群设置</button>
+/** @N entryState */
+const panel = { value: false }
+export function onGroupSettingsClick(): void { panel.value = !panel.value }
+/** @N componentProp Button#group-settings.aria-expanded */
+export function groupExpanded(): boolean { return panel.value }
```

模板的两个绑定分别导出，写、读都落在原群按钮所属页面的同一 `panel`。外层 `v-if` 仍限定实际调用：没有挂载就不调用，不把「未挂载」改成属性值 `false`。

## 已交付：清空提示、账号禁用、提示角色

这些函数也在 [Bindings.ts](analysis/src/Bindings.ts)，与上面五个入口属于同一个闭合切片。

```diff
-{{ problem || notice }} <button aria-label="关闭提示" @click="problem=''; notice=''">×</button>
+export function onCloseNotice(): void {
+  problem.value = ''
+  notice.value = ''
+}
```

**为什么改：** 内联点击没有可调用入口，提取后保留先清错误、再清提示的两次写入。不把空字串改成参数或布尔值。实际 PERS 的两个 S 按原顺序写空字符串。

```diff
-:disabled="busy || loading"
-:role="problem?'alert':'status'"
+/** @N componentProp Select#demo-account.disabled */
+export function accountDisabled(): boolean {
+  return busy.value || loading.value
+}
+/** @N componentProp Div#notice-banner.role */
+export function noticeRole(): string {
+  return problem.value ? 'alert' : 'status'
+}
```

**为什么改：** 让两个属性各有观察入口，保留原布尔短路和字符串真假。提示栏原先有 `v-if="problem || notice"`：只有通知时角色是 `status`，有错误时为 `alert`，两者都空时不调用。两个表达式原样交给内核；不在预处理里定形。

## 从整页稿抽出的选择框和返回按钮

三个选择框沿用 `query` 和 `draft` 的双向绑定改写。以群成员为例，模板给每个选项的值是成员 ID，选择后交付一个字符串。原件的 `v-if="room.group"` 和编辑区的会话条件共同决定控件是否挂载。

```diff
-<select v-if="room.group" v-model="mention" aria-label="提到群成员" :disabled="!room.canSend || busy">
+export function onMentionChanged(value: string): void { mention.value = value }
+/** @N componentProp Select#mention-member.value */
+export function mentionValue(): string { return mention.value }
```

账号选择框绑定 `account`，群主的邀请选择框绑定 `invitee`，处理方式相同。在[分析切片](analysis/src/Bindings.ts)中，按钮的 `busy || !invitee` 和提示条的 `problem || notice` 也各自原样提成无参消费入口。各取值时点及实际 CLI 结果见[绑定与交付范围](README.md)。

```diff
-<button class="back" @click="activeId=''; panel=false">‹ 会话</button>
+export function onBackClick(): void {
+  activeId.value = ''
+  panel.value = false
+}
```

回会话列表的点击由模板转交给应用，两个字段写入同一次调用。在[含群设置按钮的切片](navigation/src/GroupPanel.ts)复用同一份 `panel` 声明，因此返回后再读该面板状态的来源可定位到同一字段。

## 整页预处理示范：[ChatWorkspace.ts](workspace/src/ChatWorkspace.ts)

### 4. 暴露真实回调，不改等待方式

```diff
-async function send() {
+export async function send(): Promise<void> {
   if (!canSend.value || !room.value) return
   if (await command('send', {room:room.value.id, text:draft.value, target:mention.value})) {
     draft.value = ''; mention.value = ''
   }
 }
+interface ComposerKeyInput {
+  readonly key: string
+  readonly shiftKey: boolean
+  readonly isComposing: boolean
+}
+interface ComposerKeyDispatch {
+  preventDefault(): void
+}
+/** @N external */
+declare const composerKeyDispatch: ComposerKeyDispatch
+
-function composerKey(event: KeyboardEvent) {
+export function composerKey(event: ComposerKeyInput): void {
   if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return
-  event.preventDefault()
+  composerKeyDispatch.preventDefault()
   void send()
 }
```

**为什么改：** `send` 是表单的真实应用回调；原模板的 `@submit.prevent` 由宿主先处理，不在入口里假造事件。键盘回调则自己判断 Enter、Shift 和组字，命中时先阻止默认行为，再启动发送并立即返回 `void`。宿主在回调入口交付事件的三个实际字段，并把端口绑定到同一次事件派发；端口不是新增参数，也不是声称默认动作一定成功取消的布尔值。两种入口不能合成一个都等待发送完成的函数。禁言、忙碌或无有效草稿仍不发请求；只有原命令判成功才清草稿。

### 5. 把列表行的闭包身份交代清楚，不新增 P

```diff
-@click="selectRoom(r.id)"
+/** @N entryState */
+declare const renderedRoom: Room
+export function onRoomClick(): Promise<void> { return selectRoom(renderedRoom.id) }
```

**为什么改：** `r` 来自这次模板渲染所建立的会话行闭包，不是点击事件随意传入的 ID。候选稿声明这条已绑定的行，仍在调用时取它的 `id` 并进入原函数。联系人、待撤回消息、成员、筛选选项也按原闭包绑定。切会话仍会按忙碌状态、是否换房、未读数决定能否清草稿和发已读请求。绑定声明目前不是已获 CLI 支持的入参格式。

### 6. 声明真实 HTTP 边界，保留两次等待和失败分支

```diff
+interface FetchResponse {
+  readonly responseIdentity: unique symbol
+  readonly ok: boolean
+  json(): Promise<unknown>
+}
+interface BrowserHttp {
+  /** @N rejects ExternalFailure */
+  getView(query: { readonly user: string }): Promise<FetchResponse>
+  /** @N rejects ExternalFailure */
+  postCommand(fields: Readonly<Record<string, string>>): Promise<FetchResponse>
+}
+/** @N external */
+declare const http: BrowserHttp
-    const next = await reply<Snapshot>(await fetch('/api/view?' + new URLSearchParams({user: account.value})))
+    const next = await reply<Snapshot>(await http.getView({user: account.value}))
-    const response = await fetch('/api/command', {
-      method:'POST',
-      body:new URLSearchParams({...args, user: account.value, action})
-    })
+    const response = await http.postCommand({...args, user: account.value, action})
     const next = await reply<{room:string, view:Snapshot}>(response)
```

**为什么改：** 浏览器 Fetch 的实际实现不在分析工程里，GET、POST、表单编码与失败有原页面和 [Java HTTP 处理器](../backend/src/practice/chat/ChatServer.java)作为证据。网络拒绝不同于后端返回非 2xx；后者仍先读 JSON，再按 `ok` 和原错误字段处置。没有把 JSON 解析报错合并成网络失败，没有把 `response.json()` 记为第二次 HTTP 请求。原始 `unknown` 窄化、版本比较、卸载门控和 `finally` 清理都保留。用原始的有序字段和实际 UTF-8 表单合同交付，不把浏览器对象本身传进去。原服务端的 Content-Type、编码后字节上限与字段优先级不变。原 `await response.json()` 保留作为拒绝证据。PERS-01 会给每次带完成合同的外部端口调用一条 S；不能只增加一个 `@N external readJson` 就声称它已与原请求回执正确关联。未找到表达响应标识、独立的读取完成与可观察失败载荷的已登记合同之前，整条入口不交付。

### 7. 保留浏览器观察时点、定时派发和滚动

```diff
-onMounted(() => {
+export function onPollTick(): void {
+  if (pageVisibility.isVisible()) void refresh(true)
+}
+export function onMount(): void {
   void refresh()
-  timer = window.setInterval(() => { if (document.visibilityState === 'visible') void refresh(true) }, 1600)
-})
-onUnmounted(() => { disposed = true; if (timer !== undefined) window.clearInterval(timer) })
+  timer = pollTimerHost.setInterval(onPollTick, 1600)
+}
+export function onUnmount(): void {
+  disposed = true
+  if (timer !== undefined) pollTimerHost.clearInterval(timer)
+}
```

可见性由浏览器在原读点提供：每次定时派发先读一次；刷新等待回执后，只在原有未读、有会话的条件下再读。不能把它提前变为 `refresh` 的参数，也不能拿注册时的状态替代下一次触发时的状态。定时器合同是注册这一个回调并返回句柄，不在注册处模拟执行；卸载先置 `disposed`，再取消原句柄。

```diff
-watch(() => [room.value?.id, room.value?.messages.length], () => {
-  if (thread.value) thread.value.scrollTop = thread.value.scrollHeight
-}, {flush:'post'})
+export function onThreadLayoutChanged(): void {
+  const viewport = threadLayoutHost.currentThread()
+  if (viewport) threadLayoutHost.setScrollTop(viewport, threadLayoutHost.scrollHeight(viewport))
+}
```

观察从原 watcher 接手时开始，触发仍由会话 ID 或消息数变化并完成渲染后的原宿主绑定确定。一次同步回调内，读、写指向同一模板 ref；没有元素时不读高度、不写滚动位置。PERS 还须验证回调注册和绑定身份，不能因为接口已能编译就假定场景适配器能表达这些行为。

### 8. 解开 computed 包装，禁用按钮仍用原守卫

```diff
-const draftLength = computed(() => [...draft.value.trim()].length)
-const canSend = computed(() => !!room.value?.canSend && draftLength.value > 0 && draftLength.value <= 300 && !busy.value)
+const draftLength = { get value() { return [...draft.value.trim()].length } }
+const canSend = { get value() { return !!room.value?.canSend && draftLength.value > 0 && draftLength.value <= 300 && !busy.value } }
-<small>{{ draftLength }}/300</small><button class="primary" type="submit" :disabled="!canSend">发送</button>
+/** @N componentProp Button#send-message.disabled */
+export function sendDisabled(): boolean { return !canSend.value }
```

**为什么改：** Vue computed 不能作为零依赖工程交付。这里仅分析读取纯计算所得的值，不观察缓存身份或求值次数，因此在原读取处保留原表达式。草稿裁剪后数 Unicode 码点，300 个表情仍可发送，第 301 个才超限；不能改为 UTF-16 的字符串长度。文本区禁用是另一个出口，只看会话权限与忙碌状态。按钮未挂载时不调用该出口。按同样方式暴露了搜索占位语、提示正文、文本区禁用、编辑提示、群面板展开和邀请按钮禁用。

## 刻意没做的改动

- 不提前把会话搜索、排序、未读合计、权限守卫转换成不同算法；保留 `model.ts` 的原方法体。在 `workspace/src/model.ts` 逐字保留原文件；用工程内相对导入而非复制进工作台，也不把本地函数标成外部。
- 不把模板行替成首行，不把时间格式改为 UTC，不把没挂载的属性替成空值。不把候选稿中未覆盖的列表、宿主调度和 DOM 规则标为完成。
- 不修改原 Vue/Java 应用、正式回归或内核。可运行入口和适用范围见[使用说明](README.md#使用边界)。
