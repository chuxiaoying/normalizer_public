import { readdir, readFile, realpath, stat } from 'node:fs/promises';
import { basename, extname, join, posix, relative, resolve } from 'node:path';
import YAML from 'yaml';
import MarkdownIt from 'markdown-it';
import hljs from 'highlight.js/lib/common';
import { seedDirectory, seedTreePath } from '../../tests/tools/harness/catalog.mjs';
import { loadSeedTests } from './test-data.mjs';
import { practiceSections } from './practice.mjs';
import { attachTestPages } from './test-pages.mjs';

const md = new MarkdownIt({ html: false });
const escape = md.utils.escapeHtml;
const textDocument = /\.(md|ya?ml)$/i;
const codeLanguages = { '.mjs': 'javascript', '.java': 'java', '.ts': 'typescript', '.vue': 'vue', '.tsv': 'text' };
const referenceRoots = new Set(['design', 'usage', 'implementation', 'tests']);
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
md.renderer.rules.fence = (tokens, i) => codeBlock(tokens[i].content, tokens[i].info.trim().split(/\s+/)[0]);

// Color only the explicitly annotated before/after columns, in live and exported pages.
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
  if (!referenceRoots.has(path.split('/')[0]) || path.split('/').some(part => part.startsWith('.') || part === 'node_modules')) return null;
  return { path, anchor: hash < 0 ? '' : href.slice(hash) };
}

function updateLink(token, attribute, from, pages) {
  const href = token.attrGet(attribute);
  const link = localLink(from, href);
  if (link && attribute === 'href' && pages.has(link.path)) {
    token.attrSet(attribute, '#/' + routePath(link.path) + link.anchor);
  } else if (link) {
    token.attrSet(attribute, '/source/' + routePath(link.path) + link.anchor);
  } else if (!/^https?:\/\//i.test(href) && !(attribute === 'href' && /^mailto:/i.test(href))) {
    token.attrs = token.attrs.filter(([key]) => key !== attribute);
  }
}

function seedTokens(content, node, primary, expansionConfig) {
  const data = YAML.parse(content);
  const heading = (level, text) => {
    const tokens = md.parse('#'.repeat(level) + ' title', {});
    tokens[1].children[0].content = text;
    return tokens;
  };
  const reject = Object.hasOwn(primary, 'reject');
  return [
    ...heading(1, node.title),
    ...md.parse(data.intent, {}),
    ...heading(2, '扩散规则'),
    ...md.parse(data.expand.map(rule => '- ' + rule).join('\n'), {}),
    ...md.parse(expansionConfig ? '[查看 Java 扩散配置](' + expansionConfig + ')' : '', {}),
    ...heading(2, '输入'),
    ...md.parse(primary.source, {}),
    ...heading(2, '预处理结果'),
    ...md.parse(primary.preprocessing, {}),
    ...heading(2, reject ? '预期拒绝' : '预期 PERS'),
    ...md.parse('```yaml\n' + YAML.stringify(reject ? primary.reject : primary.expected, {lineWidth: 0}) + '```', {}),
    ...md.parse(primary.notes ?? '', {}),
  ];
}

async function readDocument(root, path, seedNode) {
  const content = await readFile(join(root, path), 'utf8');
  const from = seedNode ? posix.join(posix.dirname(path), 'original/case.yaml') : path;
  const primary = seedNode ? YAML.parse(await readFile(join(root, from), 'utf8')) : null;
  const expansionConfig = seedNode && path.startsWith(seedDirectory + '/language/java/')
    ? posix.relative(posix.dirname(from), seedDirectory + '/language/java/expand.yaml') : '';
  const markdown = seedNode || extname(path).toLowerCase() === '.md';
  const tokens = seedNode ? seedTokens(content, seedNode, primary, expansionConfig) : markdown ? md.parse(content, {}) : [];
  const headings = [];
  const used = new Set();
  let title = path.endsWith('/seeds.yaml') ? '种子清单' : basename(path);
  let hasTitle = false;
  for (let i = 0; i < tokens.length; i++) {
    if (tokens[i].type !== 'heading_open') continue;
    const level = Number(tokens[i].tag.slice(1));
    const text = textOf(tokens[i + 1].children);
    const base = seedNode && text === '扩散规则' ? 'seed-rules' : text.toLowerCase().replace(/[^\p{L}\p{N}\p{M}\s_-]/gu, '').trim().replace(/\s+/g, '-') || 'section';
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

export async function loadContent(repoRoot) {
  const root = await realpath(resolve(repoRoot));
  let tree;
  try {
    tree = YAML.parse(await readFile(join(root, seedTreePath), 'utf8'));
  } catch { /* A draft tree may be incomplete. */ }
  const seedNodes = new Map();
  function registerSeeds(nodes, folder) {
    for (const [id, node] of Object.entries(nodes)) {
      const directory = folder + '/' + id;
      if (node.children) registerSeeds(node.children, directory);
      else seedNodes.set(directory + '/seed.yaml', node);
    }
  }
  registerSeeds(tree?.nodes ?? {}, seedDirectory);
  const browse = [...await browseFiles(root, 'design'), ...await browseFiles(root, seedDirectory), seedTreePath];
  for (const section of practiceSections) browse.push(...section.entries.map(entry => entry.path));
  const browsePaths = new Set(browse);
  let seedTests;
  let catalogError;
  try {
    seedTests = loadSeedTests(root);
  } catch (error) {
    // Design drafts stay readable while the test catalog is being edited.
    catalogError = String(error.message).split('\n', 1)[0];
  }
  const entryPageFiles = new Set(Array.from(seedTests?.values() ?? []).flatMap(seed => [...seed.values()].flatMap(entry => entry.tests.map(test => test.file))));
  const pages = new Map();
  const aliases = new Map();
  const pending = new Set(browse);
  for (const path of pending) {
    if (!browsePaths.has(path)) {
      const file = join(root, path);
      const physical = await realpath(file).catch(error => {
        if (error.code === 'ENOENT' || error.code === 'ENOTDIR') return null;
        throw error;
      });
      if (!physical || relative(root, physical) !== path || !(await stat(physical)).isFile()) continue;
    }
    const doc = await readDocument(root, path, seedNodes.get(path));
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
        if (path.endsWith('/README.md') && browsePaths.has(link.path) && !aliases.has(link.path)) {
          const end = children.findIndex((item, index) => index > i && item.type === 'link_close');
          if (end !== -1) aliases.set(link.path, textOf(children.slice(i + 1, end)));
        }
      }
    }
  }
  const order = [...new Set(['design/README.md', ...aliases.keys(), ...pages.keys()])];
  const routes = new Set([...pages.keys(), ...entryPageFiles]);
  const documents = order.filter(path => pages.has(path) && path !== seedTreePath).map(path => {
    const doc = pages.get(path);
    for (const block of doc.tokens) {
      for (const inline of block.children ?? []) {
        if (inline.type === 'link_open') updateLink(inline, 'href', doc.from, routes);
        if (inline.type === 'image') updateLink(inline, 'src', doc.from, routes);
      }
    }
    const html = doc.markdown ? md.renderer.render(doc.tokens, md.options, {}) :
      '<h1>' + escape(doc.title) + '</h1>' + codeBlock(doc.content, codeLanguages[extname(path)] ?? 'yaml');
    return { path, group: group(path), title: aliases.get(path) || doc.title.replace(/^Hello World[：:]\s*/i, ''), headings: doc.headings, html };
  });
  if (seedTests) return { ...attachTestPages(documents, seedTests, tree, codeBlock), practiceSections };

  const notice = '<p class="seed-test-jump" role="status">关联测试暂不可用。' + escape(catalogError) + '</p>';
  for (const page of documents.filter(page => page.path.startsWith(seedDirectory + '/'))) {
    page.html = page.html.replace('</h1>', () => '</h1>' + notice);
  }
  return { ...attachTestPages(documents, null, tree, codeBlock), practiceSections };
}
