# 松果聊天 · 会话工作台的 AI 预处理

原件：[App.vue](../frontend/src/App.vue)、[model.ts](../frontend/src/model.ts)、[HTTP 合同](../backend/src/practice/chat/ChatServer.java)、[业务服务](../backend/src/practice/chat/ChatService.java)。工作台是松果聊天的单页应用，包含会话、通讯录、群设置和消息编辑。原应用不改动。要逐处看原码、改写和依据，见[预处理逐项 Diff](DIFF.md)。

这里分三个根目录：

- [analysis/src/Bindings.ts](analysis/src/Bindings.ts)：可单独送入正式 CLI 的、按绑定切出的最小闭合工程。同一生产/消费对使用同一份 VO 声明。此处不是整个页面已归一化的结论。
- [navigation/](navigation/)：页签和群设置的独立切片，保留页签原有联合类型和本地函数调用；不影响原最小切片的验收。
- [workspace/src/ChatWorkspace.ts](workspace/src/ChatWorkspace.ts)：覆盖工作台核心流程的严格 TS 预处理稿。保留发送、已读、好友和群命令、生命周期、回执及选择后的状态投影；当前仍有无法交付的片段，它不是已获准的分析副本。列表逐项、日期显示和 DOM 观察仍有后文列出的宿主/运算缺口。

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

## 补充切片：切换页签、展开群设置

页签在 `navigation/src/Navigation.ts`，群设置在 `navigation/src/GroupPanel.ts`。两组没有共同读写的状态，分模块交付，各组的写入和读回共用自己的 VO；`query`、`notice`、`problem` 对应与原切片相同的 App.vue 槽位，但两个根的 PERS 标识不能自动合并。

| 原绑定 / 观察点 | 入口 | 预期业务观察 |
| --- | --- | --- |
| 顶部两个页签按钮，宿主已经派发点击 | 生产 `onChatsClick()` / `onContactsClick()` | 无 P。沿原 `switchPage`，S 依次写 `page.value`、清空 `query.value`、`notice.value`、`problem.value`，R 为 `void`。点当前页也照常清空。保留 `switchPage(next)` 的原签名和函数体；只有模板绑定的两个固定实参被显式接回。 |
| 同一个搜索框的占位文案，两页均挂载 | 消费 `searchPlaceholder()` | 无 P、无 S。读同一个 `page.value`，返回对应文案。不读取或清洗搜索文字。 |
| 群设置按钮；处在会话页且选中的会话是群聊 | 生产 `onGroupSettingsClick()` / 消费 `groupExpanded()` | 前者无 P，读取并翻转 `panel.value`，R 为 `void`；后者无 P、无 S，读同一槽并返回模板实际绑定的布尔值（宿主序列化为 DOM 属性之前）。没有按钮时两者都不在调用域，不能用 `false` 代替没有观察。 |

定向查验用 `root=tests/practice/pine-chat/preprocessing/navigation` 和 `--entry 'src/Navigation.ts#<导出名>'` 或 `--entry 'src/GroupPanel.ts#<导出名>'`。源码保留原页签联合类型；生产仍拒绝该联合类型，消费仍拒绝这一比较表达式，不能把 `'chats' | 'contacts'` 当作普通 `string` 交付来迁就它。群设置的生产和消费均已通过正式 CLI 定向验证：生产写入 `NOT panel.value`，消费读回同一字段。

## 工作台生产预处理稿

| 原入口 | 稿中入口 | 不能丢的行为 |
| --- | --- | --- |
| 表单 `@submit.prevent="send"` | `send` | 模板先阻止原生表单提交，再调用原 `async` handler。无权限、空白/超长或忙碌不发请求；许可时把当次账号、会话、原草稿和提及写入 POST 表单。保留回执后的版本/销毁检查、失败提示、正常/异常路径的 busy/loading 清理。只有命令成功才清空草稿和提及。 |
| 编辑框按键 | `composerKey` | P 只含这次派发的 `key`、`shiftKey`、`isComposing`。非 Enter、Shift+Enter 和组字不调用宿主端口，也不发送；其余先对**同一次按键派发**调用 `preventDefault()`，再发起 `void send()` 并返回。即使发送守卫最终不放行，取消默认动作的调用仍发生。 |
| 列表会话点击 | `onRoomClick` | 沿 `selectRoom` 原函数；忙碌时不切换，换房间才清草稿/提及/面板/邀请项；只有标记为已读且未读数非零才 POST。会话 ID 取自当时模板捕获的行，不是假设用户传入的 P。 |
| 通讯录、撤回、群角色/禁言/邀请/退出 | 各 `on…Click` 和 `invite` | 模板选择的行或成员保留绑定身份；只在原分支调用对应命令。接受好友后切到新私聊，退群清空选择，过期回执不覆盖现有快照。 |
| 账号绑定、挂载、轮询、卸载、重新连接 | `onAccountValueChanged`、`onAccountChange`、`onMount`、`onPollTick`、`onUnmount`、`onReconnectClick` | 账号绑定与 change 回调是不同连接点；保留刷新、可见性门控、1600ms 注册、注销与过期回执门控，不将无限轮询当成一次有界调用。挂载、计时器每次触发、卸载分别观察。 |

**按键宿主边界。** `ComposerKeyInput` 是原事件传给应用的三个字段，不引用 DOM 类型。`composerKeyDispatch` 只表达原事件的同步动作，绑定同一事件，不增加 P 或模拟一个新的 DOM 对象。记录的是尝试取消默认行为，不承诺宿主原本不可取消的动作也会被取消。`send` 仍是源码可见的本地函数，不标成 external，也不改成 await。

**HTTP 边界。** `http.getView`、`http.postCommand` 分别定位真实的 `GET /api/view?user=…` 和 `POST /api/command`。交付给 HTTP 宿主的参数，是原调用当时的有序文本字段：`getView` 对 `user` 生成原查询串；`postCommand` 按原合并顺序编码表单，后写的 `user` 和 `action` 仍覆盖前面的同名字段。宿主按原 `URLSearchParams` 合同使用 UTF-8 表单编码（空格为 `+`，字面量 `+` 编为 `%2B`），POST 保留原 Content-Type 和按编码后字节计算的服务端限制。不能把表单改成 JSON。网络拒绝有真实依据，声明为 `ExternalFailure`；HTTP 非 2xx 仍先收到响应，按原程序等待 `json()`、再检查 `ok` 和失败消息。`http.readJson(response)` 在原来的第二个等待点读取同一次响应；它可独立失败，不得当成第二个 HTTP 请求，也不能合并两个 await 以消除可能发生的交错。保留宽类型 `unknown` 检查和原捕获行为，不编造后端成功数据。

## 工作台消费预处理稿

- `searchPlaceholder` 原样使用页签条件；`accountDisabled` 原样使用 `busy || loading`，不是会话状态的另一份副本。
- `noticeRole` / `noticeText` 仅在 `problem || notice` 为真时求值。失败文案优先；关闭提示按原来顺序清 `problem` 再清 `notice`，下一次渲染不挂载提示。
- `draftDisabled` / `sendDisabled` / `draftHint` 只在聊天分支且存在会话时求值。按钮禁用取反的是原 `canSend`，保留会话权限、trim 后 Unicode 码点计数、300 临界值和忙碌条件；不能改成 UTF-16 `length`。文本区的禁用条件**不检查草稿长度**。
- `groupExpanded` 另外要求群聊；`inviteDisabled` 还要求面板打开且是群主。条件不满足时不产生属性观察。
- 会话/联系人列表、未读与提及徽标、消息正文和角色文案的原表达式保留在原件和本稿的相关计算中，不作为已交付的无参属性入口。尤其是模板 `v-for` 属性要绑定真实行身份，语言区 `Intl` 时间显示须有宿主时区/格式合同；不能取首行、把本地时间改为 UTC，或用列表长度当列表内容。

## 改动许可与核对

| 设计章 | 本交付的处理 |
| --- | --- |
| 符号执行 | 保留原生分支、窄化、局部函数、await 与异常，不把严格 TS 的 `unknown` 改成具体 JSON。 |
| 多重宇宙 | 不合并 busy、无权限、HTTP 拒绝、过期回执、成功等路径。相同 UI 文案不证明相同动作。 |
| 数学化简 | 不在预处理折叠 composer 守卫、计数、过滤或布尔式，不用结果反填源程序。 |
| AI救赎 | 将 Vue ref 脱糖为同一实际实例上的字段，把模板/生命周期绑定显式化。纯 computed 的值表达式沿原读取点计算；这里的消费者不观察 computed 缓存对象身份。把真实网络边界类型化；不把本地辅助函数标成外部。 |
| 关系代数 | 原有数组操作、排序和搜索合同保留，未把 `find`、`sort`、locale 比较或码点计数硬改成不等价的指令。 |
| 业务至上 | 不删会影响请求次数的可见性、定时器、版本与销毁门控，也不把用户可见的格式、长短边界或错误默认为等价。 |
| PERS登场 | 现有状态是 E，真实事件实参是 P；外部请求和已有状态写入按时点进 S；回执是其原请求的响应；生产完成与属性返回各自独立。 |
| 统一定形 | 源码保留执行次序；不由预处理选 CASE 表达方向、不手写输出代替 CLI。 |
| 场景归一 | 生产从宿主交给应用的回调开始，消费从具体一次渲染的绑定开始；用具名、同步、无参 supplier 读同一实例。 |

不同工程的同名字段回指同一原件绑定，但 CLI 会输出各自源码定位，**不要把不同根产物中的 E 标识自动合并**。可串看的是同根同绑定，例如写、读 `draft.value` 的一对。

## 验收结果与未交付范围

基于统一 IR 主干 `647674ed` 定向检查 19 个场景入口：**10 个生成 PERS，9 个返回诊断且没有 PERS**。这是实战目录内的定向执行，不是全量回归。整页稿通过无 DOM 的 `tsc --strict --noEmit --target ES2022 --lib ES2022`，但还不是正式 CLI 可接受的整页分析工程。

| 输入根 | 已生成 PERS | 当前首个拒绝 |
| --- | --- | --- |
| `analysis` | 8/8：搜索值、草稿值的生产和消费；欢迎标题、关提示、账号禁用、提示角色。关提示的 S 先写 `problem.value` 再写 `notice.value`，两个值都是空字符串。 | 无。 |
| `navigation` | 2/5：群面板切换和属性读回。 | 两个切页入口先拒绝 `'chats' \| 'contacts'` 联合类型；搜索占位文案先拒绝投影里的比较表达式。 |
| `workspace` 生产 | 0/4：`composerKey`、`send`、`onMount`、`onThreadLayoutChanged`。 | 先在 HTTP 端口声明拒绝对象形参 `{ readonly user: string }`。这四个入口尚未走到其各自的执行体，不能把同步端口、回调或异常语义说成这次已复现的首因。 |
| `workspace` 消费 | 0/2：`sendDisabled`、`noticeRole`。 | 适配器不能跳过模块的可执行初始化。独立切片里的 `noticeRole` 已通过，不能用它替代整页观察。 |

要重放，把命令里的分析根和 `src/文件.ts#导出名` 替换为对应入口即可。可在命令首部加 `--diagnostic-format=json`；上述拒绝的错误码均为 `NORM-SCENARIO-INPUT`。

**预处理本身还缺的表达。** 发送和禁用都保留原先的 trim 后码点计数，现有 `N.trim` 对仅含 U+00A0 的草稿不等价；不能偷换成 UTF-16 `.length`。会话排序、locale 比较、模板逐行投影和宿主时区的格式化没有交付为可执行分析入口。没有把本地集合判断伪装成外部调用，也没有把未挂载的属性补成空值。HTTP 源码显式分开请求与读取同一响应体；读取失败传递原错误内容和完成身份，仍待 PERS 验证。

**宿主对照（不是 PERS）。** 以同一份表单字段分别运行原脚本和候选：成功、HTTP 非 2xx、JSON 读取失败、网络拒绝四条路径一致。含空格、字面量 `+`、中文的草稿发出的 UTF-8 表单一致，原后写的账号与动作仍覆盖同名字段；网络拒绝没有读响应体，JSON 失败没有继续读 HTTP 状态，两个失败分支保留原错误文案。
