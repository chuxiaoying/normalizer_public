// 阅读顺序和栏目名称由阅览器维护，正文始终取自实战工程。
const root = 'tests/practice/pine-chat/';
export const practiceSections = [
  ['松果聊天', [
    ['业务体验路线', 'README.md'],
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
    ['搜索、草稿与提示', 'preprocessing/analysis/src/Bindings.ts'],
    ['群设置展开状态', 'preprocessing/navigation/src/GroupPanel.ts'],
    ['页签切换（当前受限）', 'preprocessing/navigation/src/Navigation.ts'],
  ]],
  ['整页示范（非分析根）', [
    ['工作台预处理稿', 'preprocessing/workspace/src/ChatWorkspace.ts'],
    ['工作台使用的模型', 'preprocessing/workspace/src/model.ts'],
  ]],
].map(([title, entries]) => ({title, entries: entries.map(([label, file]) => ({label, path: root + file}))}));
