export const outlinePath = 'design/提纲.yaml';
export const chapterPathPrefix = 'design/chapter/';
export const designReference = /\[ref:(design-[a-z0-9]+(?:-[a-z0-9]+)*)\]/g;
export const designInlineAnchor = /<span id="(design-[a-z0-9]+(?:-[a-z0-9]+)*)">((?:(?!<\/?span\b)[^\n])+?)<\/span>/g;

function requireKeys(value, keys, location) {
  if (!value || typeof value !== 'object' || Array.isArray(value) ||
      Object.keys(value).length !== keys.length || !keys.every(key => Object.hasOwn(value, key))) {
    throw new Error(location + ' 应包含 ' + keys.join('、'));
  }
}

function hasText(value) {
  return typeof value === 'string' && value.trim().length > 0;
}

function validateSections(sections, location, level) {
  if (!Array.isArray(sections) || !sections.length) throw new Error(location + ' 至少需要一个小节');
  if (level > 6) throw new Error(location + ' 超过六级标题');
  const questions = new Set();
  for (const [index, section] of sections.entries()) {
    const item = location + ' 第 ' + (index + 1) + ' 节';
    const keys = ['question', 'intent', 'body'];
    const nested = section && Object.hasOwn(section, 'sections');
    if (nested) keys.push('sections');
    requireKeys(section, keys, item);
    if (!hasText(section.question) || /[\r\n]/.test(section.question) || !hasText(section.intent)) {
      throw new Error(item + ' 需要单行标题和非空写作意图');
    }
    const question = section.question.trim();
    const title = question.replace(designInlineAnchor, '$2');
    if (/^(?:[A-Z]+-\d+\s|[一二三四五六七八九十]+[、．.]|例[一二三四五六七八九十]+[ ·]|[①-⑳]|\d+[.．、)）]|杂质\d+)/u.test(title)) {
      throw new Error(item + ' 的标题须去掉编号：' + title);
    }
    if (questions.has(question)) throw new Error(location + ' 有重复问题：' + question);
    questions.add(question);
    if (section.body !== null && !hasText(section.body)) throw new Error(item + ' 的 body 应为 null 或 Markdown 正文');
    if (nested) validateSections(section.sections, location + ' → ' + question, level + 1);
  }
}

export function parseOutline(source, parseYaml) {
  const outline = parseYaml(source);
  requireKeys(outline, ['title', 'intro', 'chapters'], outlinePath);
  if (!hasText(outline.title) || /[\r\n]/.test(outline.title) || !hasText(outline.intro)) {
    throw new Error(outlinePath + '：需要单行标题和提纲说明');
  }
  const {chapters} = outline;
  if (!chapters || typeof chapters !== 'object' || Array.isArray(chapters) || !Object.keys(chapters).length) {
    throw new Error(outlinePath + ' 的 chapters 应按顺序列出章节');
  }
  for (const [title, chapter] of Object.entries(chapters)) {
    if (!hasText(title) || title.trim() !== title || /[\r\n/\\#?]/.test(title) || title === '.' || title === '..') {
      throw new Error(outlinePath + ' 含非法章名：' + title);
    }
    const location = outlinePath + ' → ' + title;
    requireKeys(chapter, ['intent', 'sections'], location);
    if (!hasText(chapter.intent)) throw new Error(location + ' 需要非空写作意图');
    validateSections(chapter.sections, location, 3);
  }
  return outline;
}

export function collectDesignAnchors(outline) {
  const anchors = new Map();

  function scan(sections, chapter) {
    for (const {question, body, sections: children = []} of sections) {
      let fence;
      for (const line of [question, ...(body ?? '').split(/\r?\n/)]) {
        const delimiter = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line);
        if (fence) {
          if (delimiter && delimiter[1][0] === fence[0] && delimiter[1].length >= fence.length && !delimiter[2].trim()) fence = undefined;
          continue;
        }
        if (delimiter) {
          fence = delimiter[1];
          continue;
        }
        const location = outlinePath + ' → ' + chapter + ' → ' + question;
        if (/<[a-z]+\b[^>]*\bid=["']design-/i.test(line.replace(designInlineAnchor, ''))) {
          throw new Error(location + '：设计锚点须圈定实际原文');
        }
        for (const [, id, excerpt] of line.matchAll(designInlineAnchor)) {
          if (!excerpt.trim() || anchors.has(id)) throw new Error(location + '：设计锚点为空或重复 ' + id);
          anchors.set(id, chapterPathPrefix + chapter);
        }
      }
      scan(children, chapter);
    }
  }

  for (const [chapter, {sections}] of Object.entries(outline.chapters)) scan(sections, chapter);
  return anchors;
}
