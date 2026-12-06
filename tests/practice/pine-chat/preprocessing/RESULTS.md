# 独立入口的 PERS 演示

在本页右侧目录选择一个动作。每项给出该入口的分析源码、复现命令和完整预期。同一个字段在生产入口接收新值，在消费入口按当前页面状态读回。页面挂载条件见[绑定与交付范围](README.md)。

## 写入搜索文字

[分析源码](analysis/src/Bindings.ts) · `onSearchValueChanged`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#onSearchValueChanged'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#onSearchValueChanged
  returns: void
P:
  parameters:
    value:
      position: 0
      type: text
E:
  query:
    kind: state
    source: src/Bindings.ts#query
    fields:
      value: text
R: void
S:
  - write:
      target: query.value
      value: value
```

## 读回搜索文字

[分析源码](analysis/src/Bindings.ts) · `searchValue`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#searchValue'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#searchValue
  returns: text
P:
  parameters: {}
E:
  query:
    kind: state
    source: src/Bindings.ts#query
    fields:
      value: text
R: query.value
```

## 写入消息草稿

[分析源码](analysis/src/Bindings.ts) · `onDraftValueChanged`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#onDraftValueChanged'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#onDraftValueChanged
  returns: void
P:
  parameters:
    value:
      position: 0
      type: text
E:
  draft:
    kind: state
    source: src/Bindings.ts#draft
    fields:
      value: text
R: void
S:
  - write:
      target: draft.value
      value: value
```

## 读回消息草稿

[分析源码](analysis/src/Bindings.ts) · `draftValue`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#draftValue'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#draftValue
  returns: text
P:
  parameters: {}
E:
  draft:
    kind: state
    source: src/Bindings.ts#draft
    fields:
      value: text
R: draft.value
```

## 写入演示账号

[分析源码](analysis/src/Bindings.ts) · `onAccountValueChanged`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#onAccountValueChanged'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#onAccountValueChanged
  returns: void
P:
  parameters:
    value:
      position: 0
      type: text
E:
  account:
    kind: state
    source: src/Bindings.ts#account
    fields:
      value: text
R: void
S:
  - write:
      target: account.value
      value: value
```

## 读回演示账号

[分析源码](analysis/src/Bindings.ts) · `accountValue`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#accountValue'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#accountValue
  returns: text
P:
  parameters: {}
E:
  account:
    kind: state
    source: src/Bindings.ts#account
    fields:
      value: text
R: account.value
```

## 写入提及对象

[分析源码](analysis/src/Bindings.ts) · `onMentionChanged`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#onMentionChanged'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#onMentionChanged
  returns: void
P:
  parameters:
    value:
      position: 0
      type: text
E:
  mention:
    kind: state
    source: src/Bindings.ts#mention
    fields:
      value: text
R: void
S:
  - write:
      target: mention.value
      value: value
```

## 读回提及对象

[分析源码](analysis/src/Bindings.ts) · `mentionValue`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#mentionValue'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#mentionValue
  returns: text
P:
  parameters: {}
E:
  mention:
    kind: state
    source: src/Bindings.ts#mention
    fields:
      value: text
R: mention.value
```

## 写入待邀请好友

[分析源码](analysis/src/Bindings.ts) · `onInviteeChanged`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#onInviteeChanged'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#onInviteeChanged
  returns: void
P:
  parameters:
    value:
      position: 0
      type: text
E:
  invitee:
    kind: state
    source: src/Bindings.ts#invitee
    fields:
      value: text
R: void
S:
  - write:
      target: invitee.value
      value: value
```

## 读回待邀请好友

[分析源码](analysis/src/Bindings.ts) · `inviteeValue`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#inviteeValue'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#inviteeValue
  returns: text
P:
  parameters: {}
E:
  invitee:
    kind: state
    source: src/Bindings.ts#invitee
    fields:
      value: text
R: invitee.value
```

## 账号切换何时禁用

[分析源码](analysis/src/Bindings.ts) · `accountDisabled`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#accountDisabled'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#accountDisabled
  returns: bool
P:
  parameters: {}
E:
  busy:
    kind: state
    source: src/Bindings.ts#busy
    fields:
      value: bool
  loading:
    kind: state
    source: src/Bindings.ts#loading
    fields:
      value: bool
R: busy.value OR loading.value
```

## 邀请按钮何时禁用

[分析源码](analysis/src/Bindings.ts) · `inviteDisabled`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#inviteDisabled'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#inviteDisabled
  returns: bool
P:
  parameters: {}
E:
  busy:
    kind: state
    source: src/Bindings.ts#busy
    fields:
      value: bool
  invitee:
    kind: state
    source: src/Bindings.ts#invitee
    fields:
      value: text
R: busy.value OR "" == invitee.value
```

## 提示条的角色

[分析源码](analysis/src/Bindings.ts) · `noticeRole`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#noticeRole'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#noticeRole
  returns: text
P:
  parameters: {}
E:
  problem:
    kind: state
    source: src/Bindings.ts#problem
    fields:
      value: text
R: |-
  CASE
    WHEN "" == problem.value THEN "status"
    ELSE "alert"
  END
```

## 提示条优先显示哪段文字

[分析源码](analysis/src/Bindings.ts) · `noticeText`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#noticeText'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#noticeText
  returns: text
P:
  parameters: {}
E:
  problem:
    kind: state
    source: src/Bindings.ts#problem
    fields:
      value: text
  notice:
    kind: state
    source: src/Bindings.ts#notice
    fields:
      value: text
R: |-
  CASE
    WHEN "" == problem.value THEN notice.value
    ELSE problem.value
  END
```

## 关闭提示条

[分析源码](analysis/src/Bindings.ts) · `onCloseNotice`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#onCloseNotice'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#onCloseNotice
  returns: void
P:
  parameters: {}
E:
  notice:
    kind: state
    source: src/Bindings.ts#notice
    fields:
      value: text
  problem:
    kind: state
    source: src/Bindings.ts#problem
    fields:
      value: text
R: void
S:
  - write:
      target: problem.value
      value: '""'
  - write:
      target: notice.value
      value: '""'
```

## 欢迎区的标题

[分析源码](analysis/src/Bindings.ts) · `welcomeTitle`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/analysis --entry 'src/Bindings.ts#welcomeTitle'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Bindings.ts#welcomeTitle
  returns: text
P:
  parameters: {}
E:
  loading:
    kind: state
    source: src/Bindings.ts#loading
    fields:
      value: bool
R: CASE WHEN loading.value THEN "正在连接" ELSE "选一个会话，聊点什么" END
```

## 切到会话

[分析源码](navigation/src/Navigation.ts) · `onChatsClick`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/navigation --entry 'src/Navigation.ts#onChatsClick'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Navigation.ts#onChatsClick
  returns: void
P:
  parameters: {}
E:
  page:
    kind: state
    source: src/Navigation.ts#page
    fields:
      value: text
  query:
    kind: state
    source: src/Navigation.ts#query
    fields:
      value: text
  notice:
    kind: state
    source: src/Navigation.ts#notice
    fields:
      value: text
  problem:
    kind: state
    source: src/Navigation.ts#problem
    fields:
      value: text
R: void
S:
  - write:
      target: page.value
      value: '"chats"'
  - write:
      target: query.value
      value: '""'
  - write:
      target: notice.value
      value: '""'
  - write:
      target: problem.value
      value: '""'
```

## 切到通讯录

[分析源码](navigation/src/Navigation.ts) · `onContactsClick`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/navigation --entry 'src/Navigation.ts#onContactsClick'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Navigation.ts#onContactsClick
  returns: void
P:
  parameters: {}
E:
  page:
    kind: state
    source: src/Navigation.ts#page
    fields:
      value: text
  query:
    kind: state
    source: src/Navigation.ts#query
    fields:
      value: text
  notice:
    kind: state
    source: src/Navigation.ts#notice
    fields:
      value: text
  problem:
    kind: state
    source: src/Navigation.ts#problem
    fields:
      value: text
R: void
S:
  - write:
      target: page.value
      value: '"contacts"'
  - write:
      target: query.value
      value: '""'
  - write:
      target: notice.value
      value: '""'
  - write:
      target: problem.value
      value: '""'
```

## 搜索框的占位文字

[分析源码](navigation/src/Navigation.ts) · `searchPlaceholder`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/navigation --entry 'src/Navigation.ts#searchPlaceholder'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/Navigation.ts#searchPlaceholder
  returns: text
P:
  parameters: {}
E:
  page:
    kind: state
    source: src/Navigation.ts#page
    fields:
      value: text
R: |-
  CASE
    WHEN "chats" == page.value THEN "搜索会话和消息"
    ELSE "搜索联系人"
  END
```

## 展开或收起群设置

[分析源码](navigation/src/GroupPanel.ts) · `onGroupSettingsClick`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/navigation --entry 'src/GroupPanel.ts#onGroupSettingsClick'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/GroupPanel.ts#onGroupSettingsClick
  returns: void
P:
  parameters: {}
E:
  panel:
    kind: state
    source: src/GroupPanel.ts#panel
    fields:
      value: bool
R: void
S:
  - write:
      target: panel.value
      value: NOT (panel.value)
```

## 读取群设置展开状态

[分析源码](navigation/src/GroupPanel.ts) · `groupExpanded`

```sh
implementation/tools/normalizer scenario frontend-vo-consumption tests/practice/pine-chat/preprocessing/navigation --entry 'src/GroupPanel.ts#groupExpanded'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/GroupPanel.ts#groupExpanded
  returns: bool
P:
  parameters: {}
E:
  panel:
    kind: state
    source: src/GroupPanel.ts#panel
    fields:
      value: bool
R: panel.value
```

## 返回会话列表

[分析源码](navigation/src/GroupPanel.ts) · `onBackClick`

```sh
implementation/tools/normalizer scenario frontend-vo-production tests/practice/pine-chat/preprocessing/navigation --entry 'src/GroupPanel.ts#onBackClick'
```

```yaml
schema: normalizer.pers/1
entry:
  function: src/GroupPanel.ts#onBackClick
  returns: void
P:
  parameters: {}
E:
  activeId:
    kind: state
    source: src/GroupPanel.ts#activeId
    fields:
      value: text
  panel:
    kind: state
    source: src/GroupPanel.ts#panel
    fields:
      value: bool
R: void
S:
  - write:
      target: activeId.value
      value: '""'
  - write:
      target: panel.value
      value: false
```
