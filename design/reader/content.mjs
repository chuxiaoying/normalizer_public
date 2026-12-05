import { readdir, readFile, realpath, stat } from 'node:fs/promises';
import { basename, extname, join, posix, relative, resolve } from 'node:path';
import YAML from 'yaml';
import MarkdownIt from 'markdown-it';
import hljs from 'highlight.js/lib/common';
import { designChapters, designInlineAnchor, designReference } from '../../tests/tools/harness/design-anchors.mjs';
import { seedDirectory, seedTreePath } from '../../tests/tools/harness/catalog.mjs';
import { loadSeedTests } from './test-data.mjs';
import { practiceSections } from './practice.mjs';
import { attachTestPages } from './test-pages.mjs';
import { sourceDiff } from './source-diff.mjs';
import { outlinePath, parseOutline } from './outline.mjs';
import { chapterRedirects } from './chapter-links.mjs';

const md = new MarkdownIt({ html: false });
const escape = md.utils.escapeHtml;
const textDocument = /\.(md|ya?ml)$/i;
const codeLanguages = { '.mjs': 'javascript', '.java': 'java', '.ts': 'typescript', '.vue': 'vue', '.tsv': 'text' };
const referenceRoots = new Set(['design', 'usage', 'implementation', 'tests']);
const referenceFiles = new Set(['AGENTS.md', '.githooks/pre-push']);
const sectionLabels = { java: 'Java', yaml: 'YAML', vue: 'Vue', typescript: 'TypeScript', diff: 'Diff', sql: 'SQL', text: '文本' };

function codeBlock(code, lang) {
  const language = lang === 'vue' ? 'xml' : lang;
  let content;
  if (lang === 'diff') {
    content = code.replace(/\n$/, '').split('\n').map(line => {
      let style = '';
      if (/^(--- |\+\+\+ |diff --git |index )/.test(line)) style = 'diff-meta';
      else if (line.startsWith('@@')) style = 'diff-hunk';
      else if (line.startsWith('+')) style = 'diff-add';
      else if (line.startsWith('-')) style = 'diff-del';
      return '<span class="diff-line ' + style + '">' + escape(line) + '</span>';
    }).join('\n');
  } else {
    content = hljs.getLanguage(language) ? hljs.highlight(code, { language }).value : escape(code);
  }
  const label = Object.hasOwn(sectionLabels, lang) ? sectionLabels[lang] : lang || '代码';
  return '<figure class="code-block"><figcaption>' + escape(label) + '</figcaption><pre><code class="hljs language-' +
    escape(lang) + '">' + content + '</code></pre></figure>\n';
}
md.inline.ruler.before('html_inline', 'design_excerpt', (state, silent) => {
  const {path} = state.env;
  if ((path !== outlinePath && !path?.startsWith(designChapters + '/')) ||
      !state.src.startsWith('<span id="design-', state.pos)) return false;
  designInlineAnchor.lastIndex = state.pos;
  const match = designInlineAnchor.exec(state.src);
  const end = designInlineAnchor.lastIndex;
  designInlineAnchor.lastIndex = 0;
  if (!match || match.index !== state.pos || end > state.posMax) return false;
  state.pos += match[0].length;
  if (!silent) {
    const start = state.push('design_excerpt_open', 'span', 1);
    start.attrSet('class', 'design-excerpt');
    start.attrSet('id', match[1]);
    const body = [];
    md.inline.parse(match[2], md, state.env, body);
    if (!textOf(body).trim()) throw new Error('Empty rendered design excerpt: ' + match[1]);
    state.tokens.push(...body);
    state.push('design_excerpt_close', 'span', -1);
  }
  return true;
});

md.renderer.rules.fence = (tokens, i) => codeBlock(tokens[i].content, tokens[i].info.trim().split(/\s+/)[0]);

// Color only the explicitly annotated before/after columns, in the exported reader.
md.core.ruler.after('inline', 'rewrite_columns', ({ tokens }) => {
  const styles = new Map([['🟠 原式', 'rewrite-before'], ['🟢 改写后', 'rewrite-after']]);
  let columns, index;
  for (const [i, token] of tokens.entries()) {
    if (token.type === 'table_open') columns = [];
    if (token.type === 'table_close') columns = undefined;
    if (!columns) continue;
    if (token.type === 'tr_open') index = 0;
    if (token.type !== 'th_open' && token.type !== 'td_open') continue;
    if (token.type === 'th_open') columns[index] = styles.get(tokens[i + 1]?.content);
    if (columns[index]) token.attrJoin('class', columns[index]);
    index++;
  }
});

async function browseFiles(root, folder) {
  const files = [];
  for (const entry of await readdir(join(root, folder), { withFileTypes: true })) {
    const path = posix.join(folder, entry.name);
    if (folder.startsWith(seedDirectory + '/') && entry.isDirectory() && ['original', 'cases'].includes(entry.name)) continue;
    if (entry.isDirectory() && entry.name !== 'node_modules' && !entry.name.startsWith('.')) files.push(...await browseFiles(root, path));
    if (entry.isFile() && textDocument.test(entry.name)) files.push(path);
  }
  return files.sort();
}

function group(path) {
  if (path.startsWith(seedDirectory + '/')) return path.endsWith('/seed.yaml') ? '种子详情' : '扩散配置';
  if (path.startsWith('design/')) return '设计导览';
  return '参考资料';
}

function textOf(tokens) {
  return (tokens ?? []).map(token => token.children ? textOf(token.children) : token.content).join('');
}

function routePath(path) {
  return path.split('/').map(encodeURIComponent).join('/');
}

// Local document links use reader routes so the HTML can travel with its references.
function localLink(from, href) {
  if (/^[a-z][a-z0-9+.-]*:/i.test(href) || href.startsWith('/') || href.startsWith('\\')) return null;
  let decoded;
  try { decoded = decodeURIComponent(href.split('#', 1)[0]); } catch { return null; }
  if (decoded.includes('\\') || decoded.includes('\0') || decoded.startsWith('/')) return null;
  const hash = href.indexOf('#');
  let path = decoded ? posix.join(posix.dirname(from), decoded) : from;
  if (path.endsWith('/')) path += 'README.md';
  const parts = path.split('/');
  if (!referenceFiles.has(path) && (!referenceRoots.has(parts[0]) ||
      parts.some(part => part.startsWith('.') || part === 'node_modules'))) return null;
  return { path, anchor: hash < 0 ? '' : href.slice(hash) };
}

function externalLink(href, attribute) {
  return /^https?:\/\//i.test(href) || (attribute === 'href' && /^mailto:/i.test(href));
}

function updateLink(token, attribute, target, routes) {
  if (target && attribute === 'href' && routes.has(target.path)) {
    token.attrSet(attribute, '#/' + routePath(target.path) + target.anchor);
  } else if (target) {
    token.attrSet(attribute, '/source/' + routePath(target.path) + target.anchor);
  } else if (!externalLink(token.attrGet(attribute), attribute)) {
    token.attrs = token.attrs.filter(([key]) => key !== attribute);
  }
}

async function projectTarget(root, path) {
  const physical = await realpath(join(root, path)).catch(error => {
    if (error.code === 'ENOENT' || error.code === 'ENOTDIR') return null;
    throw error;
  });
  return physical && relative(root, physical) === path ? stat(physical) : null;
}

async function lintLinks(root, links, pages) {
  const targets = new Map();
  const pageIds = new Map();
  const errors = [];
  for (const {source, href, target, attribute} of links) {
    const page = attribute === 'href' && target && pages.get(target.path);
    let problem;
    if (!target) {
      problem = '本地路径无效或不在阅览器支持的范围内';
    } else if (page && target.anchor.length > 1) {
      if (!pageIds.has(page.path)) {
        // The reader scrolls to an ID in the rendered article, including inline design excerpts.
        const ids = Array.from(page.html.matchAll(/<[a-z][^>]*?\sid="([^"]+)"/gi), match =>
          md.utils.unescapeAll(match[1]));
        pageIds.set(page.path, new Set(ids));
      }
      let id;
      try { id = decodeURIComponent(target.anchor.slice(1)); } catch { /* report the malformed fragment below */ }
      if (!pageIds.get(page.path).has(id)) problem = '找不到锚点 ' + (id ?? target.anchor);
    } else if (!page) {
      if (!targets.has(target.path)) targets.set(target.path, await projectTarget(root, target.path));
      const entry = targets.get(target.path);
      if (attribute === 'src' && !entry?.isFile()) problem = '找不到图片文件 ' + target.path;
      else if (!entry?.isFile() && !entry?.isDirectory()) problem = '找不到目标路径 ' + target.path;
      else if (target.anchor.length > 1 && (target.path === seedTreePath || entry.isDirectory())) {
        problem = '目标没有可跳转的锚点 ' + target.anchor;
      }
    }
    if (problem) errors.push(source + ' → ' + href + '：' + problem);
  }
  return [...new Set(errors)];
}

function compareSeedSource(primary) {
  const raw = md.parse(primary.source, {}).filter(token => token.type === 'fence');
  const prepared = Object.entries(primary.input);
  const writtenDiff = md.parse(primary.preprocessing ?? '', {}).some(token =>
    token.type === 'fence' && token.info.trim().split(/\s+/)[0] === 'diff');
  if (writtenDiff || raw.length !== 1 || prepared.length !== 1 ||
      !/^(?:java|typescript|ts|vue|javascript|js)$/.test(raw[0].info.trim().split(/\s+/)[0])) return undefined;

  const [[file, code]] = prepared;
  return sourceDiff(raw[0].content, code, file);
}

function heading(level, text) {
  const tokens = md.parse('#'.repeat(level) + ' title', {});
  tokens[1].children[0].content = text;
  return tokens;
}

function outlineMarkdown(text, location, level = 3, offset = 0) {
  const tokens = md.parse(text, {path: outlinePath});
  if (tokens.some(token => token.type === 'heading_open' && Number(token.tag.slice(1)) <= level)) {
    throw new Error(outlinePath + ' → ' + location + '：正文中的标题须低于提纲所属小节');
  }
  for (const token of tokens) {
    token.meta = { ...token.meta, outlineLocation: location };
    if (token.type === 'heading_open' || token.type === 'heading_close') {
      token.tag = 'h' + (Number(token.tag.slice(1)) + offset);
    }
  }
  return tokens;
}

function sectionTokens(items, location, {overview, level = 3, progress}) {
  const tokens = [];
  const offset = overview ? 0 : -1;
  for (const {question, intent, body, sections = []} of items) {
    const item = location + ' → ' + question;
    tokens.push(...heading(level + offset, question));
    if (progress) {
      progress.total++;
      if (body !== null) progress.written++;
    }
    if (overview || (body === null && sections.length === 0)) {
      const note = overview ? intent.split('\n').map(line => '> ' + line).join('\n') : intent;
      tokens.push(...outlineMarkdown(note, item, level, offset));
    }
    if (body !== null) tokens.push(...outlineMarkdown(body, item, level, offset));
    tokens.push(...sectionTokens(sections, item, {overview, level: level + 1, progress}));
  }
  return tokens;
}

function chapterTitle(file) {
  return basename(file, '.md').replace(/^\d+-/, '');
}

function outlineTokens({title, intro, chapters}) {
  const tokens = [];
  const chapterNumber = new Intl.NumberFormat('zh-CN-u-nu-hanidec');
  const progress = {total: 0, written: 0};
  for (const [index, [file, items]] of Object.entries(chapters).entries()) {
    const title = chapterTitle(file);
    tokens.push(...heading(2, '第' + chapterNumber.format(index + 1) + '章　' + title));
    tokens.push(...sectionTokens(items, title, {overview: true, progress}));
  }
  return [
    ...heading(1, title),
    ...outlineMarkdown(intro, 'intro'),
    ...outlineMarkdown('正文已填写 **' + progress.written + ' / ' + progress.total + '** 节。', '正文进度'),
    ...tokens,
  ];
}

function seedTokens(content, node, primary, expansionConfig, anchors) {
  const data = YAML.parse(content);
  const reject = Object.hasOwn(primary, 'reject');
  const citations = new Map();
  const intent = data.intent.replace(designReference, (_, id) => {
    if (!citations.has(id)) {
      const path = anchors.get(id);
      const title = basename(path, '.md').replace(/^\d+-/, '');
      const href = posix.relative(posix.dirname(primary.file), path) + '#' + id;
      citations.set(id, {number:citations.size + 1, label:title + ' · ' + id.slice('design-'.length), href});
    }
    const {number, href} = citations.get(id);
    return '[\\[' + number + '\\]](' + href + ')';
  });
  const statement = md.parse(intent, {});
  const missing = new Map([...citations].map(([id, {href}]) => [md.normalizeLink(href), id]));
  for (const token of statement.flatMap(block => block.children ?? [])) {
    const href = token.attrGet('href');
    if (token.type === 'link_open' && missing.has(href)) {
      token.attrSet('id', 'cite-' + missing.get(href));
      missing.delete(href);
    }
  }
  if (missing.size) throw new Error(primary.file + ': design citations must render as inline links');
  const rules = md.parse(data.expand.map(({rule}) => '- ' + rule).join('\n'), {});
  rules.filter(token => token.type === 'list_item_open').forEach((token, index) =>
    token.attrSet('id', data.expand[index].id));
  return [
    ...heading(1, node.title),
    ...heading(2, '证明意图'),
    ...statement,
    ...heading(2, '扩散规则'),
    ...rules,
    ...md.parse(expansionConfig ? '[查看 Java 扩散配置](' + expansionConfig + ')' : '', {}),
    ...heading(2, '输入'),
    ...md.parse(primary.source, {}),
    ...(primary.preprocessing ? [
      ...heading(2, '预处理结果'),
      ...md.parse(primary.preprocessing, {}),
    ] : []),
    ...heading(2, reject ? '预期拒绝' : '预期 PERS'),
    ...md.parse('```yaml\n' + YAML.stringify(reject ? primary.reject : primary.expected, {lineWidth: 0}) + '```', {}),
    ...md.parse(primary.notes ?? '', {}),
    ...heading(2, '参考文献'),
    ...md.parse([...citations.values()].map(({number, label, href}) =>
      number + '. [' + label + '](' + href + ')').join('\n'), {}),
  ];
}

function describeDocument(path, from, tokens, markdown, content = '', seedNode) {
  const headings = [];
  const used = new Set();
  let title = basename(path);
  let hasTitle = false;
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i].type !== 'heading_open') continue;
    const level = Number(tokens[i].tag.slice(1));
    const text = textOf(tokens[i + 1].children);
    const base = seedNode && text === '扩散规则' ? 'seed-rules' : text.toLowerCase().replace(/[^\p{L}\p{N}\p{M}\s_-]/gu, '').trim().replace(/ /g, '-') || 'section';
    let id = base;
    let n = 0;
    while (used.has(id)) id = base + '-' + ++n;
    used.add(id);
    tokens[i].attrSet('id', id);
    if (!hasTitle && level === 1) {
      title = text;
      hasTitle = true;
    } else headings.push({ id, text, level });
  }
  return { path, from, title, headings, tokens, content, markdown };
}

async function readDocument(root, path, seedNode, primary, anchors) {
  const content = await readFile(join(root, path), 'utf8');
  const from = primary?.file ?? path;
  const expansionConfig = seedNode && path.startsWith(seedDirectory + '/language/java/')
    ? posix.relative(posix.dirname(from), seedDirectory + '/language/java/expand.yaml') : '';
  const markdown = seedNode || extname(path).toLowerCase() === '.md';
  const tokens = seedNode ? seedTokens(content, seedNode, primary, expansionConfig, anchors) :
    markdown ? md.parse(content, {path}) : [];
  return describeDocument(path, from, tokens, markdown, content, seedNode);
}

function chapterDocument(file, items) {
  const path = designChapters + '/' + file;
  const title = chapterTitle(file);
  return describeDocument(path, outlinePath, [
    ...heading(1, title), ...sectionTokens(items, title, {overview: false}),
  ], true);
}

function chapterAnchors(chapters) {
  const anchors = new Map();
  for (const {path, tokens} of chapters) {
    for (const token of tokens.flatMap(token => token.children ?? [])) {
      if (token.type === 'text' && /<[a-z]+\b[^>]*\bid=["']design-/i.test(token.content)) {
        throw new Error(path + ': design anchor must enclose its source text: ' + token.content);
      }
      if (token.type !== 'design_excerpt_open') continue;
      const id = token.attrGet('id');
      if (anchors.has(id)) throw new Error(path + ': duplicate rendered design anchor: ' + id);
      anchors.set(id, path);
    }
  }
  return anchors;
}

function chapterLink(target, anchors) {
  if (!target?.path.startsWith(designChapters + '/') || !target.anchor) return target;
  let section;
  try { section = decodeURIComponent(target.anchor.slice(1)); } catch { return target; }
  const destination = chapterRedirects[target.path + '#' + section];
  if (destination) return {path: destination.path, anchor: '#' + encodeURIComponent(destination.section)};
  return {path: anchors.get(section) ?? target.path, anchor: target.anchor};
}

export async function loadContent(repoRoot, {checkLinks = false} = {}) {
  const root = await realpath(resolve(repoRoot));
  const chapterFiles = (await readdir(join(root, designChapters))).filter(file => file.endsWith('.md')).sort();
  const outline = parseOutline(await readFile(join(root, outlinePath), 'utf8'), chapterFiles);
  const chapters = Object.entries(outline.chapters).map(([file, items]) => chapterDocument(file, items));
  const prepared = new Map(chapters.map(doc => [doc.path, doc]));
  prepared.set(outlinePath, describeDocument(outlinePath, outlinePath, outlineTokens(outline), true));
  const tree = YAML.parse(await readFile(join(root, seedTreePath), 'utf8'));
  const anchors = chapterAnchors(chapters);
  const seedTests = loadSeedTests(root, anchors);
  const seedNodes = [];
  function registerNodes(nodes, parentId = null) {
    for (const [name, node] of Object.entries(nodes)) {
      const id = parentId ? parentId + '/' + name : name;
      const path = seedDirectory + '/' + id + '/seed.yaml';
      seedNodes.push({id, parentId, title:node.title, scope:node.scope, path:seedTests.has(path) ? path : undefined});
      if (node.children) registerNodes(node.children, id);
    }
  }
  registerNodes(tree.nodes);
  const seedPages = new Map(seedNodes.filter(node => node.path).map(node => [node.path, node]));
  const browse = [...await browseFiles(root, 'design'), ...await browseFiles(root, seedDirectory)];
  for (const section of practiceSections) browse.push(...section.entries.map(entry => entry.path));
  const browsePaths = new Set(browse);
  const entryPageFiles = new Set([...seedTests.values()].flatMap(seed => [seed.primary, ...seed.variants].map(test => test.file)));
  const pages = new Map();
  const pending = new Set(browse);
  for (const path of pending) {
    if (path === seedTreePath) continue;
    if (!browsePaths.has(path) && !(await projectTarget(root, path))?.isFile()) continue;
    const doc = prepared.get(path) ?? await readDocument(root, path, seedPages.get(path), seedTests.get(path)?.primary, anchors);
    pages.set(path, doc);
    for (const token of doc.tokens) {
      const children = token.children ?? [];
      for (let i = 0; i < children.length; i++) {
        if (children[i].type !== 'link_open') continue;
        const link = localLink(doc.from, children[i].attrGet('href'));
        if (!link) continue;
        if (!entryPageFiles.has(link.path) && (textDocument.test(link.path) || Object.hasOwn(codeLanguages, extname(link.path)))) {
          pending.add(link.path);
        }

      }
    }
  }
  const routes = new Set([...pages.keys(), ...entryPageFiles]);
  const firstSeed = seedNodes.find(node => node.path).path;
  const links = [];
  const documents = [...pages.values()].map(doc => {
    const references = [];
    const {path} = doc;
    for (const block of doc.tokens) {
      for (const inline of block.children ?? []) {
        const attribute = inline.type === 'link_open' ? 'href' : inline.type === 'image' ? 'src' : null;
        if (!attribute) continue;
        const href = inline.attrGet(attribute);
        const target = chapterLink(localLink(doc.from, href), anchors);
        if (checkLinks && !externalLink(href, attribute)) {
          let source = path;
          if (block.meta?.outlineLocation) source += ' → ' + block.meta.outlineLocation;
          else if (block.map && doc.from === path) {
            const [start, end] = block.map;
            source += ':' + (start + 1);
            if (end > start + 1) source += '-' + end;
          }
          links.push({source, href, target, attribute});
        }
        if (inline.attrGet('id')?.startsWith('cite-')) references.push([target.path, target.anchor.slice(1)]);
        if (attribute === 'href' && target?.path === seedTreePath) inline.attrSet('href', '#/' + routePath(firstSeed));
        else updateLink(inline, attribute, target, routes);
      }
    }
    const html = doc.markdown ? md.renderer.render(doc.tokens, md.options, {path}) :
      '<h1>' + escape(doc.title) + '</h1>' + codeBlock(doc.content, codeLanguages[extname(path)] ?? 'yaml');
    return { path, group: group(path), title: doc.title, headings: doc.headings, html, references };
  });
  attachTestPages(documents, seedTests, seedNodes, codeBlock, compareSeedSource);
  const byPath = new Map(documents.map(page => [page.path, page]));
  for (const page of documents) {
    for (const [path, id] of page.references ?? []) {
      const target = byPath.get(path);
      target.citedBy ??= {};
      (target.citedBy[id] ??= []).push(page.path);
    }
    delete page.references;
  }
  const content = {pages:documents, seedNodes, practiceSections, outlinePath,
    chapterRedirects, designAnchorPaths: Object.fromEntries(anchors)};
  if (checkLinks) {
    for (const [href, {path, section}] of Object.entries(chapterRedirects)) {
      links.push({source: 'design/reader/chapter-links.mjs', href, target: {path, anchor: '#' + section}, attribute: 'href'});
    }
    content.linkErrors = await lintLinks(root, links, byPath);
  }
  return content;
}
