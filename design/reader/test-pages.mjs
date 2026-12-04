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

function analysisInput(test, codeBlock) {
  const sources = Object.entries(test.input).map(([file, source]) => {
    const language = file.endsWith('.java') ? 'java' : 'typescript';
    return '<p class="test-path" id="source-' + escape(file) + '"><code>' + escape(file) + '</code></p>' + codeBlock(source, language);
  }).join('');
  const extra = Object.fromEntries(Object.entries(test).filter(([key]) =>
    !['name','file','directory','input','manifests','manifestContents','intent','entry','expected','reject'].includes(key)));
  return sources +
    (test.manifests.length ? '<h3>工程清单</h3>' + test.manifests.map(file =>
      '<p><code>' + escape(file) + '</code></p>' + codeBlock(test.manifestContents[file], file.endsWith('.json') ? 'json' : 'xml')).join('') : '') +
    (Object.keys(extra).length ? '<h3>运行约定</h3>' + codeBlock(YAML.stringify(extra), 'yaml') : '');
}

function detail(seed, nodeId, test, primary, registration, input, codeBlock) {
  const label = primary ? '主用例' : '扩散用例';
  const title = primary ? seed.title : test.name === 'original' ? test.entry : test.name;
  const outcome = test.reject ? '预期拒绝' : '预期 PERS';
  const headings = [{id:'input',text:'分析输入',level:2},{id:'outcome',text:outcome,level:2}];
  const context = '<nav class="seed-links">' + link(seed.path, '返回种子详情 · ' + seed.title) +
    link(expansionPath, '本叶扩散索引', nodeId) + '</nav>';
  const html = context + '<h1>' + escape(title) + '</h1><section class="case-body"><p>' + escape(test.intent) +
    '</p><p class="test-path">' + label + ' · ' + escape(registration.seedId) + ' · ' + escape(registration.runner) + ' · <code>' + escape(test.entry) +
    '</code></p><h2 id="input">分析输入</h2>' + input +
    '<h2 id="outcome">' + outcome + '</h2>' + codeBlock(YAML.stringify(test.reject ?? test.expected, {lineWidth:0}), 'yaml') + '</section>';
  return {path:test.file, group:'测试用例', title, html, headings, seedNode:nodeId, intent:test.intent};
}

function inlineCase(file, label) {
  return '<details class="inline-case" data-case="' + escape(file) + '"><summary>' +
    escape(label) + '</summary></details>';
}

export function attachTestPages(pages, seedTests, tree, codeBlock, catalog) {
  const byPath = new Map(pages.map(page => [page.path, page]));
  const aliases = {};
  const expansionGroups = [];
  const seedNodes = [];
  const indexHeadings = [];
  let total = 0;

  const plan = new Map();
  for (const topic of Object.values({...catalog?.plan.topics, ...catalog?.plan.compositions})) {
    for (const record of topic.seeds) plan.set(record.id, record);
  }
  const syntax = Object.entries(catalog?.syntax.families ?? {}).flatMap(([family, data]) =>
    Object.entries(data.leaves).map(([leaf, record]) => ({family, leaf, ...record})));

  function sources(seedId, folder) {
    return Object.entries(catalog.origins.origins).filter(([, record]) => record.seed === seedId)
      .map(([id, record]) => {
        const path = seedDirectory + '/' + record.source;
        const label = {primary:'主用例来源', merged:'并入主用例', derived:'归入扩散用例'}[record.status] || record.status;
        const source = byPath.has(path) ? link(path, record.source) : escape(record.source);
        const trace = {来源基线:catalog.origins.baseline, 主题:catalog.manifest.seeds[id], 分母登记:plan.get(id)};
        const evidence = syntax.filter(item => item.seed === id);
        if (evidence.length) trace.Java语法证据 = evidence;
        return '<details class="entry-index"><summary>' + escape(label + ' · ' + id) + '</summary><p>' +
          source + (record.case ? ' · ' + link(folder + '/' + record.case, '对应扩散用例') : '') +
          '</p>' + (record.reason || record.contribution ? '<p>' + escape(record.reason || record.contribution) + '</p>' : '') +
          codeBlock(YAML.stringify(trace), 'yaml') + '</details>';
      }).join('');
  }

  function renderNodes(nodes, directory, parents = [], parentId = null) {
    let firstPath;
    for (const [id, node] of Object.entries(nodes)) {
      const folder = directory + '/' + id;
      const item = {id, title:node.title, parentId, scope:node.scope};
      seedNodes.push(item);
      const bookmark = treePath + '#' + id;
      if (node.children) {
        const childPath = renderNodes(node.children, folder, [...parents, node.title], id);
        if (childPath) aliases[bookmark] = childPath;
        firstPath ??= childPath;
        continue;
      }
      const seed = node.seed && byPath.get(folder + '/seed.yaml');
      if (!seed) continue;
      item.path = seed.path;
      seed.seedNode = id;
      aliases[bookmark] = seed.path;
      firstPath ??= seed.path;
      if (!seedTests) continue;
      const metadata = seedTests.get(seed.path);
      const caption = '<p class="tree-scope">' + escape(node.scope) + '</p>';
      const primaryFile = folder + '/original/case.yaml';
      const inlineGroups = [];
      const groups = [];
      let expanded = 0;
      for (const registration of metadata.entries) {
        const {entry, legacyDirectory, tests} = registration;
        const list = [];
        const cases = [];
        for (const test of tests) {
          const primary = test.file === primaryFile;
          const input = analysisInput(test, codeBlock);
          const page = detail(seed, id, test, primary, registration, input, codeBlock);
          pages.push(page);
          // Published entry bookmarks identified a variant with #case-<name>.
          aliases[legacyDirectory + '/original/case.yaml#case-' + test.name] = test.file;
          aliases[tests[0].file + '#case-' + test.name] = test.file;
          aliases[legacyDirectory + '/' + test.name + '/case.yaml'] = test.file;
          if (primary) {
            for (const source of Object.keys(test.input)) {
              const route = (test.directory + '/' + source).split('/').map(encodeURIComponent).join('/');
              seed.html = seed.html.replaceAll('href="#/' + route + '"',
                'href="#/' + seed.path + '#source-' + encodeURIComponent(source) + '"');
            }
            const entry = '<p>' + link(primaryFile, '查看独立用例') + '</p><p class="test-path">' + escape(registration.seedId) + ' · ' + escape(registration.runner) + ' · <code>' + escape(test.entry) + '</code></p>';
            const files = '<details class="inline-case"><summary>查看实际分析输入</summary><section class="case-body"><p>' +
              escape(test.intent) + '</p>' + input + '</section></details>';
            seed.html = seed.html.replace(/<h2 id="预期/, match => entry + files + match);
            continue;
          }
          expanded++;
          cases.push(inlineCase(test.file, test.name === 'original' ? test.entry : test.name));
          list.push('<li>' + link(test.file, test.name === 'original' ? test.entry : test.name) +
            '<p>' + escape(test.intent) + '</p></li>');
        }
        if (cases.length) inlineGroups.push('<details class="entry-index"><summary>' + escape(registration.runner + ' · ' + entry) + ' · ' +
          cases.length + ' 例</summary>' + cases.join('') + '</details>');
        if (list.length) groups.push('<details class="entry-index"><summary>' + escape(entry) +
          ' <small>' + list.length + ' 例</small></summary><ul>' + list.join('') + '</ul></details>');
      }
      const trail = [...parents,node.title].join(' › ');
      const rules = '<h2 id="seed-rules">扩散规则</h2><ul>' + node.expand.map(rule => '<li>' + escape(rule) + '</li>').join('') + '</ul>';
      seed.html = seed.html.replaceAll('href="#/' + treePath + '"', 'href="#/' + seed.path + '#seed-rules"');
      seed.html = seed.html.replace('</h1>', () => '</h1>' + caption).replace('<h2 ', () => rules + '<h2 ');
      seed.html += '<h2 id="seed-tests">扩散用例（' + expanded + '）</h2>' + (inlineGroups.join('') || '<p>暂无扩散用例</p>') +
        '<p>' + link(expansionPath, '全部种子的扩散用例索引', id) + '</p><h2 id="seed-origins">来源与登记</h2>' + sources(node.seed, folder);
      seed.headings.unshift({id:'seed-rules', text:'扩散规则', level:2});
      seed.headings.push({id:'seed-tests',text:'扩散用例（' + expanded + '）',level:2}, {id:'seed-origins',text:'来源与登记',level:2});
      indexHeadings.push({id,text:node.title,level:2});
      expansionGroups.push('<details class="seed-index-group"><summary id="' + escape(id) + '">' + escape(trail) +
        ' <small>' + expanded + ' 例</small></summary><nav class="seed-links">' +
        link(seed.path,'种子正文') + '</nav>' + (groups.join('') || '<p>暂无扩散用例</p>') + '</details>');
      total += expanded;
    }
    return firstPath;
  }

  aliases[treePath] = renderNodes(tree?.nodes ?? {}, seedDirectory + '/primary') ?? seedDirectory + '/README.md';
  if (!seedTests) return {pages, aliases, seedNodes};
  pages.push({path:expansionPath,title:'扩散用例索引',group:'种子导航',headings:indexHeadings,
    html:'<h1>扩散用例索引</h1><p class="tree-scope">' + total + ' 个用例，按所属种子和运行入口排列。</p>' + expansionGroups.join('')});
  const registry = byPath.get(seedDirectory + '/seeds.yaml');
  registry.html = registry.html.replace('</h1>', () => '</h1><nav class="seed-links">' + link(treePath,'种子树') + link(expansionPath,'扩散用例索引') + '</nav>');
  return {pages, aliases, seedNodes};
}
