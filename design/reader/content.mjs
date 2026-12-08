import { readdir, readFile, realpath, stat } from 'node:fs/promises';
import { basename, extname, join, posix, relative, resolve } from 'node:path';
import YAML from 'yaml';
import MarkdownIt from 'markdown-it';
import Token from 'markdown-it/lib/token.mjs';
import hljs from 'highlight.js/lib/common';
import { chapterPathPrefix, collectDesignAnchors, designInlineAnchor, designReference, outlinePath, parseOutline } from '../outline.mjs';
import { seedDirectory, seedTreePath } from '../../tests/tools/harness/catalog.mjs';
import { loadSeedTests } from './test-data.mjs';
import { practiceSections } from './practice.mjs';
import { attachTestPages } from './test-pages.mjs';
import { sourceDiff } from './source-diff.mjs';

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
  if (path !== outlinePath || !state.src.startsWith('<span id="design-', state.pos)) return false;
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
  if (path === outlinePath) return '提纲';
  if (path.startsWith(chapterPathPrefix)) return '章节';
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

function heading(level, text, {markup = false, href} = {}) {
  const tokens = md.parse('#'.repeat(level) + ' title');
  const inline = tokens[1];
  if (markup) {
    inline.children = [];
    md.inline.parse(text, md, {path: outlinePath}, inline.children);
  } else inline.children[0].content = text;
  if (href) {
    const [open, , close] = md.parseInline('[title](#target)')[0].children;
    open.attrSet('href', href);
    open.attrSet('class', 'outline-section');
    open.attrSet('title', '阅读正文');
    inline.children = [open, ...inline.children, close];
  }
  return tokens;
}

function outlineMarkdown(text, location, chapter = false) {
  const tokens = md.parse(text, chapter ? {path: outlinePath} : {});
  if (tokens.some(token => token.type === 'heading_open')) {
    throw new Error(outlinePath + ' → ' + location + '：标题须声明在 sections 中');
  }
  for (const token of tokens) token.meta = {...token.meta, outlineLocation: location};
  return tokens;
}

function sectionTokens(items, location, level = 2) {
  const tokens = [];
  for (const {question, intent, body, sections = []} of items) {
    const item = location + ' → ' + question;
    const title = heading(level, question, {markup: true});
    title[0].meta = {section: {intent, hasBody: body !== null}};
    tokens.push(...title);
    const content = body ?? (sections.length ? undefined : intent);
    if (content) tokens.push(...outlineMarkdown(content, item, body !== null));
    tokens.push(...sectionTokens(sections, item, level + 1));
  }
  return tokens;
}

function outlineGroup(className, tag = 'div') {
  const token = new Token(tag + '_open', tag, 1);
  token.attrSet('class', className);
  return token;
}

function outlineBranches(chapter) {
  const {title, sections} = chapter;
  let index = 0;

  function branch(level) {
    const list = outlineGroup('outline-branches', 'ul');
    list.attrSet('role', 'list');
    const tokens = [list];
    while (sections[index]?.level === level) {
      const {id, text, intent} = sections[index++];
      const label = heading(level + 1, text, {href: '#' + encodeURIComponent(title + '/' + id)});
      label[0].attrSet('class', 'outline-topic-title');
      tokens.push(outlineGroup('outline-node', 'li'), outlineGroup('outline-note'), ...label);
      tokens.push(...outlineMarkdown(intent, title + ' → ' + text), new Token('div_close', 'div', -1));
      if (sections[index]?.level > level) tokens.push(...branch(level + 1));
      tokens.push(new Token('li_close', 'li', -1));
    }
    tokens.push(new Token('ul_close', 'ul', -1));
    return tokens;
  }

  return branch(2);
}

function outlineTokens({title, intro}, chapters) {
  const tokens = [
    outlineGroup('outline-intro'), ...heading(1, title), ...outlineMarkdown(intro, 'intro'),
    new Token('div_close', 'div', -1),
  ];
  for (const chapter of chapters) {
    const label = heading(2, chapter.title, {href: '#' + encodeURIComponent(chapter.title)});
    tokens.push(outlineGroup('outline-chapter'), outlineGroup('outline-chapter-intro'), ...label);
    tokens.push(...outlineMarkdown(chapter.intent, chapter.title), new Token('div_close', 'div', -1));
    tokens.push(...outlineBranches(chapter), new Token('div_close', 'div', -1));
  }
  return tokens;
}

function seedTokens(content, node, primary, expansionConfig, anchors) {
  const data = YAML.parse(content);
  const reject = Object.hasOwn(primary, 'reject');
  const citations = new Map();
  const intent = data.intent.replace(designReference, (_, id) => {
    if (!anchors.has(id)) return '**〔失效设计引用 ' + id + '〕**';
    if (!citations.has(id)) {
      const path = anchors.get(id);
      const title = basename(path);
      const href = posix.relative(posix.dirname(primary.file), outlinePath) + '#' + id;
      citations.set(id, {number:citations.size + 1, label:title + ' · ' + id.slice('design-'.length), href});
    }
    const {number, href} = citations.get(id);
    return '[\\[' + number + '\\]](' + href + ')';
  });
  const statement = md.parse(intent, {});
  const waitingForDesign = !data.intent.match(designReference);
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
    ...(waitingForDesign ? md.parse('> ⚠️ **设计锚点待裁决**。这颗种子尚未关联设计原文。', {}) : []),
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
    ...(citations.size ? [
      ...heading(2, '参考文献'),
      ...md.parse([...citations.values()].map(({number, label, href}) =>
        number + '. [' + label + '](' + href + ')').join('\n'), {}),
    ] : []),
  ];
}

function describeDocument(path, from, tokens, markdown, content = '', seedNode) {
  const headings = [];
  const sections = [];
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
    } else {
      const entry = {id, text, level};
      headings.push(entry);
      if (tokens[i].meta?.section) sections.push({...entry, ...tokens[i].meta.section});
    }
  }
  return { path, from, title, headings, sections, tokens, content, markdown };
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

function chapterDocument(title, items) {
  return describeDocument(chapterPathPrefix + title, outlinePath, [
    ...heading(1, title), ...sectionTokens(items, title),
  ], true);
}

function chapterTargets(chapters, anchors) {
  const targets = new Map();
  for (const {path, title, headings} of chapters) {
    targets.set(title, {path, anchor:''});
    for (const {id} of headings) {
      targets.set(title + '/' + id, {path, anchor: '#' + encodeURIComponent(id)});
    }
  }
  for (const [id, path] of anchors) targets.set(id, {path, anchor: '#' + id});
  return targets;
}

function chapterLink(target, targets) {
  if (target?.path !== outlinePath || !target.anchor) return target;
  let section;
  try { section = decodeURIComponent(target.anchor.slice(1)); } catch { return target; }
  return targets.get(section) ?? target;
}

export async function loadContent(repoRoot, {checkLinks = false} = {}) {
  const root = await realpath(resolve(repoRoot));
  const outline = parseOutline(await readFile(join(root, outlinePath), 'utf8'), YAML.parse);
  const chapters = Object.entries(outline.chapters).map(([title, {intent, sections}]) => ({...chapterDocument(title, sections), intent}));
  const prepared = new Map(chapters.map(doc => [doc.path, doc]));
  prepared.set(outlinePath, describeDocument(outlinePath, outlinePath, outlineTokens(outline, chapters), true));
  const tree = YAML.parse(await readFile(join(root, seedTreePath), 'utf8'));
  const anchors = collectDesignAnchors(outline);
  const targets = chapterTargets(chapters, anchors);
  const missingDesignReferences = [];
  const designReferenceErrors = [];
  const seedTests = loadSeedTests(root, anchors, {
    onMissingDesignReference: document => missingDesignReferences.push(posix.join(seedDirectory, document)),
    onInvalidDesignReference: issue => designReferenceErrors.push(issue),
  });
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
  const browse = [...prepared.keys(), ...await browseFiles(root, 'design'), ...await browseFiles(root, seedDirectory)];
  for (const section of practiceSections) browse.push(...section.entries.map(entry => entry.path));
  const browsePaths = new Set(browse);
  const entryPageFiles = new Set([...seedTests.values()].flatMap(seed => [seed.primary, ...seed.variants].map(test => test.file)));
  const pages = new Map();
  const pending = new Set(browse);
  const images = new Map();
  for (const path of pending) {
    if (path === seedTreePath) continue;
    if (!browsePaths.has(path) && !(await projectTarget(root, path))?.isFile()) continue;
    const doc = prepared.get(path) ?? await readDocument(root, path, seedPages.get(path), seedTests.get(path)?.primary, anchors);
    pages.set(path, doc);
    for (const token of doc.tokens) {
      const children = token.children ?? [];
      for (let i = 0; i < children.length; i++) {
        if (children[i].type === 'image') {
          const link = localLink(doc.from, children[i].attrGet('src'));
          if (link?.path.endsWith('.png') && !images.has(link.path) && (await projectTarget(root, link.path))?.isFile()) {
            const data = await readFile(join(root, link.path));
            images.set(link.path, 'data:image/png;base64,' + data.toString('base64'));
          }
        }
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
  const unrenderedAnchors = new Set(anchors.keys());
  const documents = [...pages.values()].map(doc => {
    const references = [];
    const {path} = doc;
    for (const block of doc.tokens) {
      for (const inline of block.children ?? []) {
        if (inline.type === 'design_excerpt_open' && anchors.get(inline.attrGet('id')) === path) {
          unrenderedAnchors.delete(inline.attrGet('id'));
        }
        const attribute = inline.type === 'link_open' ? 'href' : inline.type === 'image' ? 'src' : null;
        if (!attribute) continue;
        const href = inline.attrGet(attribute);
        const target = chapterLink(localLink(doc.from, href), targets);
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
        else if (attribute === 'src' && images.has(target?.path)) inline.attrSet('src', images.get(target.path));
        else updateLink(inline, attribute, target, routes);
      }
    }
    const html = doc.markdown ? md.renderer.render(doc.tokens, md.options, {path}) :
      '<h1>' + escape(doc.title) + '</h1>' + codeBlock(doc.content, codeLanguages[extname(path)] ?? 'yaml');
    const page = {path, group: group(path), title: doc.title, headings: doc.headings, html, references};
    if (doc.sections.length) page.sections = doc.sections.map(({id, text, level, hasBody}) => ({id, text, level, hasBody}));
    return page;
  });
  if (unrenderedAnchors.size) throw new Error('设计锚点缺少渲染原文：' + [...unrenderedAnchors].join('、'));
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
  const content = {pages:documents, seedNodes, practiceSections, outlinePath};
  if (checkLinks) {
    content.linkErrors = await lintLinks(root, links, byPath);
    content.designReferenceErrors = designReferenceErrors;
    content.missingDesignReferences = missingDesignReferences;
  }
  return content;
}
