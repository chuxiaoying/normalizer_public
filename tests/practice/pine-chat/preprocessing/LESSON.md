# 从一次提及读懂 PERS

打开群聊，在「提到群成员」里选许芒。发送前，这一操作能改变什么？回到原模板找 `<select v-if="room.group" v-model="mention" …>`。选项交付的值是成员 ID `xu`；原页面把它保存在 `mention`。选「不提醒成员」时交付空字符串。页面还没有发送请求。[Vue 原件](../frontend/src/App.vue)

## 一次写入，一次读回

在仓库根目录执行。两条命令使用同一个零包依赖的[分析切片](analysis/src/Bindings.ts)。

```sh
root=tests/practice/pine-chat/preprocessing/analysis
implementation/tools/normalizer scenario frontend-vo-production "$root" --entry 'src/Bindings.ts#onMentionChanged'
implementation/tools/normalizer scenario frontend-vo-consumption "$root" --entry 'src/Bindings.ts#mentionValue'
```

生产入口的一份完整预期如下。把许芒的 ID 代入 `value`，唯一的动作就是把 `xu` 写进当前实例的 `mention.value`。清空选择走同一条规则，只是写入的值换成空字符串。

```yaml
E:
  mention:
    fields:
      value: text
    kind: state
    source: src/Bindings.ts#mention
P:
  parameters:
    value:
      position: 0
      type: text
R: void
S:
- write:
    target: mention.value
    value: value
entry:
  function: src/Bindings.ts#onMentionChanged
  returns: void
schema: normalizer.pers/1
```

消费入口回答同一选择框此刻选中了谁。它读取同一声明，没有事件入参，也没有写入动作。两次 CLI 各自分析一个入口；它们靠同一份实例字段接上，第二条命令不会读取第一条命令的运行内存。

```yaml
E:
  mention:
    fields:
      value: text
    kind: state
    source: src/Bindings.ts#mention
P:
  parameters: {}
R: mention.value
entry:
  function: src/Bindings.ts#mentionValue
  returns: text
schema: normalizer.pers/1
```

私聊没有这个选择框，所以不会执行该消费入口。群聊里选中「不提醒成员」时控件已经挂载，取得的是空字符串。这两种情形在页面上有不同的观察结果。[场景归一](../../../../design/chapters/09-场景归一.md)

## 换一个有顺序的动作

把浏览器窗口缩窄，打开群设置后点击会话标题旁的返回按钮，原模板执行 `activeId=''; panel=false`。先预测草稿、提及和已读位置是否会变，再运行：

```sh
root=tests/practice/pine-chat/preprocessing/navigation
implementation/tools/normalizer scenario frontend-vo-production "$root" --entry 'src/GroupPanel.ts#onBackClick'
```

结果的 S 只有两次写入，先清空当前会话 ID，再关闭面板，R 为 `void`。原件把换房时清草稿的代码放在 `selectRoom`；这个返回按钮没有调用它。私聊也有返回按钮，即使面板原本已经关闭，仍执行第二次写入。[分析切片](navigation/src/GroupPanel.ts)

## 在相邻入口辨认工具缺口

顶部页签与搜索占位文案共用 `page`。在仓库根目录分别运行：

```sh
root=tests/practice/pine-chat/preprocessing/navigation
implementation/tools/normalizer scenario frontend-vo-consumption "$root" --entry 'src/Navigation.ts#searchPlaceholder'
implementation/tools/normalizer --diagnostic-format=json scenario frontend-vo-production "$root" --entry 'src/Navigation.ts#onContactsClick'
```

第一条返回按 `page.value` 选择「搜索会话和消息」或「搜索联系人」的 CASE。第二条沿真实点击进入 `switchPage('contacts')`，当前 CLI 报 `NORM-ENGINE-FAILURE`、`panic_kind=UNEXPECTED`、`result=not-produced`。原码要求依次写页签、清搜索、清通知、清错误；保留这个集中处理切页的本地函数和联合类型。用同一命令换成 `onChatsClick` 可复现另一按钮。[页签源码](navigation/src/Navigation.ts)

全部独立入口的调用域、预期和当前限制见[绑定与交付范围](README.md)。要看发送后另一位成员实际收到了什么，继续[双身份消息演练](../CONVERSATION.md)。
