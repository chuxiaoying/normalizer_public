import YAML from 'yaml';

export const outlinePath = 'design/提纲.yaml';

function requireKeys(value, keys, location) {
  if (!value || typeof value !== 'object' || Array.isArray(value) ||
      Object.keys(value).length !== keys.length || !keys.every(key => Object.hasOwn(value, key))) {
    throw new Error(location + ' 应包含 ' + keys.join('、'));
  }
}

function hasText(value) {
  return typeof value === 'string' && value.trim().length > 0;
}

export function parseOutline(source, chapterFiles) {
  const outline = YAML.parse(source);
  requireKeys(outline, ['title', 'intro', 'chapters'], outlinePath);
  if (!hasText(outline.title) || /[\r\n]/.test(outline.title) || !hasText(outline.intro)) {
    throw new Error(outlinePath + '：需要单行标题和提纲说明');
  }
  requireKeys(outline.chapters, chapterFiles, outlinePath + ' 的 chapters（按章节文件名填写）');
  for (const [file, sections] of Object.entries(outline.chapters)) {
    const chapter = outlinePath + ' → ' + file;
    if (!Array.isArray(sections) || !sections.length) throw new Error(chapter + ' 至少需要一个小节');
    const questions = new Set();
    for (const [index, section] of sections.entries()) {
      const item = chapter + ' 第 ' + (index + 1) + ' 节';
      requireKeys(section, ['question', 'intent', 'body'], item);
      if (!hasText(section.question) || /[\r\n]/.test(section.question) || !hasText(section.intent)) {
        throw new Error(item + ' 需要单行问题和写作要求');
      }
      const question = section.question.trim();
      if (questions.has(question)) throw new Error(chapter + ' 有重复问题：' + question);
      questions.add(question);
      if (section.body !== null && !hasText(section.body)) throw new Error(item + ' 的 body 应为 null 或 Markdown 正文');
    }
  }
  return outline;
}
