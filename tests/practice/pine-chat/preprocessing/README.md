# 松果聊天 · 会话工作台的 AI 预处理

原件：[App.vue](../frontend/src/App.vue)、[model.ts](../frontend/src/model.ts)、[HTTP 合同](../backend/src/practice/chat/ChatServer.java)、[业务服务](../backend/src/practice/chat/ChatService.java)。工作台是松果聊天的单页应用，包含会话、通讯录、群设置和消息编辑。原应用不改动。要逐处看原码、改写和依据，见[预处理逐项 Diff](DIFF.md)。

两个分析根和一个整页源码示范目录：

- [analysis/src/Bindings.ts](analysis/src/Bindings.ts)：可单独送入正式 CLI 的、按绑定切出的最小闭合工程。同一生产/消费对使用同一份 VO 声明。此处不是整个页面已归一化的结论。
- [navigation/src/Navigation.ts](navigation/src/Navigation.ts)：页签和群设置的独立切片，保留页签原有联合类型和本地函数调用；不影响原最小切片的验收。
- [workspace/src/ChatWorkspace.ts](workspace/src/ChatWorkspace.ts)：严格 TS 整页预处理示范，**不是分析根，不提交 CLI**。保留发送、已读、好友和群命令、生命周期、回执及选择后的状态投影；当前仍有无法交付的片段，它不是已获准的分析副本。列表逐项、日期显示和 DOM 观察仍有后文列出的宿主/运算缺口。

## 可交付的入口和出口

从仓库根执行，根目录不包含 Vue、包依赖、HTML、预期或产物：

```sh
root=tests/practice/pine-chat/preprocessing/analysis
implementation/tools/normalizer scenario frontend-vo-production "$root" --entry 'src/Bindings.ts#onSearchValueChanged'
implementation/tools/normalizer scenario frontend-vo-consumption "$root" --entry 'src/Bindings.ts#searchValue'
implementation/tools/normalizer scenario frontend-vo-production "$root" --entry 'src/Bindings.ts#onDraftValueChanged'
implementation/tools/normalizer scenario frontend-vo-consumption "$root" --entry 'src/Bindings.ts#draftValue'
implementation/tools/normalizer scenario frontend-vo-consumption "$root" --entry 'src/Bindings.ts#welcomeTitle'
```

| 原绑定 / 进入条件 | 生产或消费 | 独立推导的业务观察 |
| --- | --- | --- |
| 全局搜索 `input v-model="query"`；Vue 已经确定要交付新的字符串 | `onSearchValueChanged(value)` | P 是这次交付的字符串；S 写原实例的 `query.value` 一次；R 为 `void`。不将去空格、转小写、过滤或查远端挪进这个监听。 |
| 同一个搜索框的显示值；该元素在两页都存在 | `searchValue()` | 无 P、无 S，读取 E 中的 `query.value` 并原样返回，包括前后空格。 |
| 聊天编辑框 `textarea v-model="draft"`；已挂载且 Vue 已交付字符串 | `onDraftValueChanged(value)` | P 是文本；S 只更新 `draft.value`；R 为 `void`。不等于提交消息。 |
| 同一个编辑框的显示值；`page !== 'contacts'` 且当前会话存在 | `draftValue()` | 无 P、无 S，返回已有 `draft.value`。没有选中会话时不存在该绑定，不执行该入口。 |
| 欢迎区标题；`page !== 'contacts'` 且没有当前会话 | `welcomeTitle()` | 无 P、无 S；已有 `loading` 为真得到「正在连接」，否则得到「选一个会话，聊点什么」。隐藏欢迎区不等于返回空字符串。 |

输入的观察点在 Vue 的文本绑定交付之后，不是在浏览器开始一次原始 `InputEvent` 时。输入法组字等 Vue 尚未交付值的事件不调用该入口。消费入口由原模板调用域限定；上层不挂载时不调用 supplier，返回值里不造 `null`、空文本或 `false` 作为「没有观察」的替代。

### 选择框、提示和邀请按钮

继续用上面的 `analysis` 根，将 `--entry` 设为 `src/Bindings.ts#导出名`。下表的「生产」和「消费」分别使用 `frontend-vo-production` 和 `frontend-vo-consumption`。两份完整的提及示例可在[实战讲解](LESSON.md)中对照。

| 原绑定与调用域 | 入口 | 从原件可推出的观察 | CLI 结果 |
| --- | --- | --- | --- |
| 演示账号，页面上已挂载的 select | 生产 `onAccountValueChanged`、消费 `accountValue` | Vue 交付字符串后写入 `account.value`，属性读回该字段。另一个 `@change` 回调才负责重置页面并刷新。 | 两份 PERS |
| 群聊编辑区，选中成员或「不提醒成员」 | 生产 `onMentionChanged`、消费 `mentionValue` | 写、读同一 `mention.value`，选择成员或清空都无 HTTP 动作。 | 两份 PERS |
| 群主打开群设置，选中待邀请好友或空选项 | 生产 `onInviteeChanged`、消费 `inviteeValue` | 写、读同一 `invitee.value`。另点邀请按钮才提交命令。 | 两份 PERS |
| 同一群主邀请区域的按钮 | 消费 `inviteDisabled` | `busy.value || !invitee.value`；空选择禁用，已选好友仍受忙碌约束。 | 引擎诊断，无 PERS |
| 账号选择框的禁用属性 | 消费 `accountDisabled` | 忙碌或正在加载时禁用。 | PERS |
| 提示条已挂载，可见错误或通知 | 消费 `noticeRole`、`noticeText` | 错误优先，角色为 alert，否则为 status；正文取第一个非空的错误或通知文本。 | 角色有 PERS，正文返回引擎诊断 |
| 提示条上的关闭按钮 | 生产 `onCloseNotice` | 先清 `problem.value` 再清 `notice.value`；返回 void。 | PERS |

`inviteDisabled` 和 `noticeText` 在正式 CLI 上均返回 `NORM-ENGINE-FAILURE`（`UNEXPECTED`），标准输出为空。可在 `scenario` 前加 `--diagnostic-format=json` 查看诊断。保留原有字符串取反和短路取值，供后续用同一入口复核。

## 补充切片：切换页签、展开群设置

页签在 `navigation/src/Navigation.ts`，群设置在 `navigation/src/GroupPanel.ts`。两组没有共同读写的状态，分模块交付，各组的写入和读回共用自己的 VO；`query`、`notice`、`problem` 对应与原切片相同的 App.vue 槽位，但两个根的 PERS 标识不能自动合并。

| 原绑定 / 观察点 | 入口 | 预期业务观察 |
| --- | --- | --- |
| 顶部两个页签按钮，宿主已经派发点击 | 生产 `onChatsClick()` / `onContactsClick()` | 无 P。沿原 `switchPage`，S 依次写 `page.value`、清空 `query.value`、`notice.value`、`problem.value`，R 为 `void`。点当前页也照常清空。保留 `switchPage(next)` 的原签名和函数体；只有模板绑定的两个固定实参被显式接回。 |
| 同一个搜索框的占位文案，两页均挂载 | 消费 `searchPlaceholder()` | 无 P、无 S。读同一个 `page.value`，返回对应文案。不读取或清洗搜索文字。 |
| 群设置按钮；处在会话页且选中的会话是群聊 | 生产 `onGroupSettingsClick()` / 消费 `groupExpanded()` | 前者无 P，读取并翻转 `panel.value`，R 为 `void`；后者无 P、无 S，读同一槽并返回模板实际绑定的布尔值（宿主序列化为 DOM 属性之前）。没有按钮时两者都不在调用域，不能用 `false` 代替没有观察。 |
| 窄屏返回按钮；聊天页有选中会话 | 生产 `onBackClick()` | 依次写空的 `activeId.value` 和为假的 `panel.value`，无入参，R 为 void。 |

定向查验用 `root=tests/practice/pine-chat/preprocessing/navigation` 和 `--entry 'src/Navigation.ts#<导出名>'` 或 `--entry 'src/GroupPanel.ts#<导出名>'`。原联合类型下，搜索占位文案已能产出两臂 CASE。两个页签点击仍在生产适配阶段触发 `NORM-ENGINE-FAILURE`（`UNEXPECTED`），没有 PERS。返回按钮的两次写入也可独立复现。群设置的生产和消费均已通过正式 CLI 定向验证：生产写入 `NOT panel.value`，消费读回同一字段。

## 工作台生产预处理稿

| 原入口 | 稿中入口 | 不能丢的行为 |
| --- | --- | --- |
| 表单 `@submit.prevent="send"` | `send` | 模板先阻止原生表单提交，再调用原 `async` handler。无权限、空白/超长或忙碌不发请求；许可时把当次账号、会话、原草稿和提及写入 POST 表单。保留回执后的版本/销毁检查、失败提示、正常/异常路径的 busy/loading 清理。只有命令成功才清空草稿和提及。 |
| 编辑框按键 | `composerKey` | P 只含这次派发的 `key`、`shiftKey`、`isComposing`。非 Enter、Shift+Enter 和组字不调用宿主端口，也不发送；其余先对**同一次按键派发**调用 `preventDefault()`，再发起 `void send()` 并返回。即使发送守卫最终不放行，取消默认动作的调用仍发生。 |
| 列表会话点击 | `onRoomClick` | 沿 `selectRoom` 原函数；忙碌时不切换，换房间才清草稿/提及/面板/邀请项；只有标记为已读且未读数非零才 POST。会话 ID 取自当时模板捕获的行，不是假设用户传入的 P。 |
| 通讯录、撤回、群角色/禁言/邀请/退出 | 各 `on…Click` 和 `invite` | 模板选择的行或成员保留绑定身份；只在原分支调用对应命令。接受好友后切到新私聊，退群清空选择，过期回执不覆盖现有快照。 |
| 账号绑定、挂载、轮询、卸载、重新连接 | `onAccountValueChanged`、`onAccountChange`、`onMount`、`onPollTick`、`onUnmount`、`onReconnectClick` | 账号绑定与 change 回调是不同连接点；保留刷新、可见性门控、1600ms 注册、注销与过期回执门控，不将无限轮询当成一次有界调用。挂载、计时器每次触发、卸载分别观察。 |

**按键宿主边界。** `ComposerKeyInput` 是原事件传给应用的三个字段，不引用 DOM 类型。`composerKeyDispatch` 只表达原事件的同步动作，绑定同一事件，不增加 P 或模拟一个新的 DOM 对象。记录的是尝试取消默认行为，不承诺宿主原本不可取消的动作也会被取消。`send` 仍是源码可见的本地函数，不标成 external，也不改成 await。

**HTTP 边界。** `http.getView`、`http.postCommand` 分别定位真实的 `GET /api/view?user=…` 和 `POST /api/command`。交付给 HTTP 宿主的参数，是原调用当时的有序文本字段：`getView` 对 `user` 生成原查询串；`postCommand` 按原合并顺序编码表单，后写的 `user` 和 `action` 仍覆盖前面的同名字段。宿主按原 `URLSearchParams` 合同使用 UTF-8 表单编码（空格为 `+`，字面量 `+` 编为 `%2B`），POST 保留原 Content-Type 和按编码后字节计算的服务端限制。不能把表单改成 JSON。网络拒绝有真实依据，声明为 `ExternalFailure`；HTTP 非 2xx 仍先收到响应，按原程序等待 `json()`、再检查 `ok` 和失败消息。在原来的第二个等待点保留同一次响应的 `response.json()`；它可独立失败，不得当成第二个 HTTP 请求，也不能合并两个 await 以消除可能发生的交错。保留宽类型 `unknown` 检查和原捕获行为，不编造后端成功数据。

## 工作台消费预处理稿

- `searchPlaceholder` 原样使用页签条件；`accountDisabled` 原样使用 `busy || loading`，不是会话状态的另一份副本。
- `noticeRole` / `noticeText` 仅在 `problem || notice` 为真时求值。失败文案优先；关闭提示按原来顺序清 `problem` 再清 `notice`，下一次渲染不挂载提示。
- `draftDisabled` / `sendDisabled` / `draftHint` 只在聊天分支且存在会话时求值。按钮禁用取反的是原 `canSend`，保留会话权限、trim 后 Unicode 码点计数、300 临界值和忙碌条件；不能改成 UTF-16 `length`。文本区的禁用条件**不检查草稿长度**。
- `groupExpanded` 另外要求群聊；`inviteDisabled` 还要求面板打开且是群主。条件不满足时不产生属性观察。
- 会话/联系人列表、未读与提及徽标、消息正文和角色文案的原表达式保留在原件和本稿的相关计算中，不作为已交付的无参属性入口。尤其是模板 `v-for` 属性要绑定真实行身份，语言区 `Intl` 时间显示须有宿主时区/格式合同；不能取首行、把本地时间改为 UTC，或用列表长度当列表内容。

不同工程的同名字段回指同一原件绑定，但 CLI 会输出各自源码定位，**不要把不同根产物中的 E 标识自动合并**。可串看的是同根同绑定，例如写、读 `draft.value` 的一对。

## 使用边界

- `analysis` 和群设置切片是独立、闭合的入口。搜索值、草稿值、关闭提示、欢迎标题、账号禁用、提示角色和群设置各自保留原绑定的调用范围。
- 切页取值和点击保留原联合类型和原分支，不能改成任意字符串或提早计算来迁就适配器。
- 整页示范不作为正式 CLI 的分析输入。发送、刷新、轮询等入口不能绕过真实响应体读取；集合、文本和逐行渲染的缺口必须按原业务合同闭合。`response.json()` 仍按原件读取同一次响应体。
