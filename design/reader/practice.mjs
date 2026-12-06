// 阅读顺序和栏目名称由阅览器维护，正文始终取自实战工程。
const root = 'tests/practice/pine-chat/';
export const practiceSections = [
  ['松果聊天', [
    ['业务体验路线', 'README.md'],
    ['聊天界面演示', 'SCREENS.md'],
    ['双身份演练 · 发送、已读与撤回', 'CONVERSATION.md'],
    ['从一次提及读懂 PERS', 'preprocessing/LESSON.md'],
    ['全部独立入口的 PERS', 'preprocessing/RESULTS.md'],
  ]],
  ['原应用', [
    ['会话工作台 · Vue', 'frontend/src/App.vue'],
    ['消息与会话模型', 'frontend/src/model.ts'],
    ['Java HTTP 入口', 'backend/src/practice/chat/ChatServer.java'],
    ['聊天业务规则', 'backend/src/practice/chat/ChatService.java'],
  ]],
  ['AI 预处理', [
    ['绑定、入口与交付范围', 'preprocessing/README.md'],
    ['逐项改写对照', 'preprocessing/DIFF.md'],
  ]],
  ['独立分析切片', [
    ['输入、选择与提示', 'preprocessing/analysis/src/Bindings.ts'],
    ['群设置与返回会话', 'preprocessing/navigation/src/GroupPanel.ts'],
    ['页签点击与搜索占位文案', 'preprocessing/navigation/src/Navigation.ts'],
  ]],
  ['整页示范（非分析根）', [
    ['工作台预处理稿', 'preprocessing/workspace/src/ChatWorkspace.ts'],
    ['工作台使用的模型', 'preprocessing/workspace/src/model.ts'],
  ]],
].map(([title, entries]) => ({title, entries: entries.map(([label, file]) => ({label, path: root + file}))}));
