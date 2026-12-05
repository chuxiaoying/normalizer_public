import { designChapters } from '../../tests/tools/harness/design-anchors.mjs';

// Plain Markdown heading links that predate the move into the outline.
const movedHeadings = [
  ['01-符号执行.md', '规则区', '01-符号执行.md', 'design-se-01'],
  ['01-符号执行.md', 'se-02-执行覆盖与缺口', '04-AI救赎.md', 'design-se-02'],
  ['01-符号执行.md', 'se-03-宽类型值按源码语义执行', '04-AI救赎.md', 'design-se-03'],
  ['02-多重宇宙.md', '规则区', '02-多重宇宙.md', 'design-mv-02'],
  ['04-AI救赎.md', '交付前的准入', '04-AI救赎.md', '事前拒绝'],
  ['04-AI救赎.md', '交给-normalizer-的是什么', '04-AI救赎.md', 'design-bounded-analysis'],
  ['04-AI救赎.md', '动态调用与本地依赖', '04-AI救赎.md', 'design-dynamic-call'],
  ['04-AI救赎.md', 'ai-10-组件属性投影必须同步无参', '09-场景归一.md', 'ai-10-组件属性投影必须同步无参'],
  ['05-关系代数.md', '二把-sql-和循环放进同一个算式', '05-关系代数.md', 'sql-其实是关系代数'],
  ['05-关系代数.md', '其他局部扩展', '04-AI救赎.md', '映射指令的适用范围'],
  ['07-PERS登场.md', '规则区', '07-PERS登场.md', 'pers-正式定义'],
  ['09-场景归一.md', '规则区', '09-场景归一.md', '最简单的场景'],
  ['09-场景归一.md', '前端消费--这一次渲染给属性什么值', '09-场景归一.md', '前端消费'],
];

export const chapterRedirects = Object.fromEntries(movedHeadings.map(([from, fragment, to, section]) => [
  designChapters + '/' + from + '#' + fragment,
  {path: designChapters + '/' + to, section},
]));
