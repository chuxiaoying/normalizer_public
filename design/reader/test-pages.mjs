import YAML from 'yaml';
import { seedDirectory } from '../../tests/e2e/harness/catalog.mjs';

const treePath = seedDirectory + '/seed-tree.yaml';
const expansionPath = seedDirectory + '/expanded-cases';

function escape(value) {
  return String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;').replaceAll('"', '&quot;');
}

function link(path, text, anchor = '') {
  const route = path.split('/').map(encodeURIComponent).join('/');
  return '<a href="#/' + escape(route) + (anchor ? '#' + encodeURIComponent(anchor) : '') + '">' + escape(text) + '</a>';
}

function detail(seed, nodeId, test, primary, codeBlock) {
  const sources = Object.entries(test.input).map(([file, source]) => {
    const language = file.endsWith('.java') ? 'java' : 'typescript';
    return '<p class="test-path" id="source-' + escape(file) + '"><code>' + escape(file) + '</code></p>' + codeBlock(source, language);
  }).join('');
  const label = primary ? '主用例' : '扩散用例';
  const title = primary ? seed.title : test.name === 'original' ? test.entry : test.name;
  const outcome = test.reject ? '预期拒绝' : '预期 PERS';
  const headings = [{id:'input',text:'分析输入',level:2},{id:'outcome',text:outcome,level:2}];
  const extra = Object.fromEntries(Object.entries(test).filter(([key]) =>
    !['name','file','directory','input','manifests','manifestContents','intent','entry','expected','reject'].includes(key)));
  const context = '<nav class="seed-links">' + link(treePath, '种子树', nodeId) + link(seed.path, seed.title) +
    link(expansionPath, '本叶扩散索引', nodeId) + '</nav>';
  const html = context + '<h1>' + escape(title) + '</h1><p>' + escape(test.intent) +
    '</p><p class="test-path">' + label + ' · <code>' + escape(test.entry) +
    '</code></p><h2 id="input">分析输入</h2>' + sources +
    (test.manifests.length ? '<h3>工程清单</h3>' + test.manifests.map(file =>
      '<p><code>' + escape(file) + '</code></p>' + codeBlock(test.manifestContents[file], file.endsWith('.json') ? 'json' : 'xml')).join('') : '') +
    (Object.keys(extra).length ? '<h3>运行约定</h3>' + codeBlock(YAML.stringify(extra), 'yaml') : '') +
    '<h2 id="outcome">' + outcome + '</h2>' + codeBlock(YAML.stringify(test.reject ?? test.expected, {lineWidth:0}), 'yaml');
  return {path:test.file, group:'测试用例', title, html, headings, seedNode:nodeId, intent:test.intent};
}

export function attachTestPages(pages, seedTests, tree, codeBlock) {
  const byPath = new Map(pages.map(page => [page.path, page]));
  const aliases = {};
  const expansionGroups = [];
  const branches = [];
  const navigation = [];
  const indexHeadings = [];
  let total = 0;

  function renderNodes(nodes, directory, parents = [], parentId = null) {
    return Object.entries(nodes).map(([id, node]) => {
      navigation.push({id, title:node.title, parentId, hasSeed: Boolean(node.seed)});
      const folder = directory + '/' + id;
      const title = escape(node.title);
      const caption = '<p class="tree-scope">' + escape(node.scope) + '</p>';
      if (node.children) {
        if (parents.length < 2) branches.push({id,text:node.title,level:parents.length + 2});
        const nested = renderNodes(node.children, folder, [...parents, node.title], id);
        return '<details class="tree-branch"' + (parents.length === 0 ? ' open' : '') + '><summary id="' +
          escape(id) + '">' + title + '</summary>' + caption + '<div class="tree-children">' + nested + '</div></details>';
      }
      if (!node.seed) return '<section class="tree-leaf" id="' + escape(id) + '"><h3>' + title +
        '</h3>' + caption + '<p class="tree-scope">预留 · 尚无主用例</p></section>';

      const seed = byPath.get(folder + '/seed.md');
      const metadata = seedTests.get(seed.path);
      const primaryFile = folder + '/original/case.yaml';
      const treeLink = link(treePath, '返回种子树', id);
      const groups = [];
      let expanded = 0;
      for (const {entry, legacyDirectory, tests} of metadata.entries) {
        const list = [];
        for (const test of tests) {
          const primary = test.file === primaryFile;
          const page = detail(seed, id, test, primary, codeBlock);
          pages.push(page);
          // Published entry bookmarks identified a variant with #case-<name>.
          aliases[legacyDirectory + '/original/case.yaml#case-' + test.name] = test.file;
          aliases[tests[0].file + '#case-' + test.name] = test.file;
          aliases[legacyDirectory + '/' + test.name + '/case.yaml'] = test.file;
          if (primary) {
            for (const source of Object.keys(test.input)) {
              const route = (test.directory + '/' + source).split('/').map(encodeURIComponent).join('/');
              seed.html = seed.html.replaceAll('href="#/' + route + '"',
                'href="#/' + primaryFile + '#source-' + encodeURIComponent(source) + '"');
            }
            continue;
          }
          expanded++;
          list.push('<li>' + link(test.file, test.name === 'original' ? test.entry : test.name) +
            '<p>' + escape(test.intent) + '</p></li>');
        }
        if (list.length) groups.push('<details class="entry-index"><summary>' + escape(entry) +
          ' <small>' + list.length + ' 例</small></summary><ul>' + list.join('') + '</ul></details>');
      }
      const expansionLink = link(expansionPath, '扩散用例（' + expanded + '）', id);
      const intent = '<div class="tree-intent"><strong>主用例意图</strong><p>' + escape(node.primary_intent) +
        '</p><strong>扩散方向</strong><ul>' + node.expand.map(rule => '<li>' + escape(rule) + '</li>').join('') + '</ul></div>';
      seed.seedNode = id;
      seed.html = seed.html.replaceAll('href="#/' + treePath + '"', 'href="#/' + treePath + '#' + id + '"');
      seed.html = '<nav class="seed-links">' + treeLink + link(primaryFile,'正式主用例') + expansionLink + '</nav>' + seed.html +
        '<section id="seed-tests"><h2>关联测试用例</h2><nav class="seed-links">' + link(primaryFile,'正式主用例') + expansionLink + '</nav></section>';
      seed.headings.push({id:'seed-tests',text:'关联测试用例',level:2});
      const trail = [...parents,node.title].join(' › ');
      indexHeadings.push({id,text:node.title,level:2});
      expansionGroups.push('<details class="seed-index-group"><summary id="' + escape(id) + '">' + escape(trail) +
        ' <small>' + expanded + ' 例</small></summary><nav class="seed-links">' + treeLink +
        link(seed.path,'种子正文') + '</nav>' + (groups.join('') || '<p>暂无扩散用例</p>') + '</details>');
      total += expanded;
      return '<section class="tree-leaf" id="' + escape(id) + '"><h3>' + title + '</h3>' + intent +
        '<nav class="seed-links">' + link(seed.path,'种子正文') + link(primaryFile,'正式主用例') + expansionLink + '</nav></section>';
    }).join('');
  }

  const html = renderNodes(tree.nodes, seedDirectory + '/primary');
  const treePage = byPath.get(treePath);
  Object.assign(treePage, {title:'种子树', group:'种子导航', navigation, headings:branches, html:'<h1>种子树</h1><nav class="seed-links">' +
    link(expansionPath,'全部扩散用例（' + total + '）') + '</nav><div class="seed-tree">' + html + '</div>'});
  pages.push({path:expansionPath,title:'扩散用例索引',group:'种子导航',headings:indexHeadings,
    html:'<h1>扩散用例索引</h1><p class="tree-scope">' + total + ' 个用例，按所属种子和运行入口排列。</p>' + expansionGroups.join('')});
  const registry = byPath.get(seedDirectory + '/seeds.yaml');
  registry.html = registry.html.replace('</h1>', () => '</h1><nav class="seed-links">' + link(treePath,'种子树') + link(expansionPath,'扩散用例索引') + '</nav>');
  return {pages, aliases};
}
