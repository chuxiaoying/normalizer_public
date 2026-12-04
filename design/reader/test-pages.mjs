import YAML from 'yaml';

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
    !['name','file','directory','input','manifests','manifestContents','intent','runner','entry','source','preprocessing','notes','expected','reject'].includes(key)));
  return sources +
    (test.manifests.length ? '<h3>工程清单</h3>' + test.manifests.map(file =>
      '<p><code>' + escape(file) + '</code></p>' + codeBlock(test.manifestContents[file], file.endsWith('.json') ? 'json' : 'xml')).join('') : '') +
    (Object.keys(extra).length ? '<h3>运行约定</h3>' + codeBlock(YAML.stringify(extra), 'yaml') : '');
}

function detail(seed, nodeId, test, primary, input, codeBlock) {
  const label = primary ? '主用例' : '扩散用例';
  const title = primary ? seed.title : test.name;
  const outcome = test.reject ? '预期拒绝' : '预期 PERS';
  const headings = [{id:'input',text:'分析输入',level:2},{id:'outcome',text:outcome,level:2}];
  const context = '<nav class="seed-links">' + link(seed.path, '返回种子详情 · ' + seed.title) + '</nav>';
  const html = context + '<h1>' + escape(title) + '</h1><section class="case-body"><p>' + escape(test.intent) +
    '</p><p class="test-path">' + label + ' · ' + escape(test.runner) + ' · <code>' + escape(test.entry) +
    '</code></p><h2 id="input">分析输入</h2>' + input +
    '<h2 id="outcome">' + outcome + '</h2>' + codeBlock(YAML.stringify(test.reject ?? test.expected, {lineWidth:0}), 'yaml') + '</section>';
  return {path:test.file, group:'测试用例', title, html, headings, seedNode:nodeId, intent:test.intent};
}

function inlineCase(file, label) {
  return '<details class="inline-case" data-case="' + escape(file) + '"><summary>' +
    escape(label) + '</summary></details>';
}

export function attachTestPages(pages, seedTests, seedNodes, codeBlock) {
  const byPath = new Map(pages.map(page => [page.path, page]));
  for (const node of seedNodes) {
    if (!node.path) continue;
    const seed = byPath.get(node.path);
    const {primary, variants} = seedTests.get(node.path);
    seed.seedNode = node.id;
    seed.html = seed.html.replace('</h1>', () => '</h1><p class="tree-scope">' + escape(node.scope) + '</p>');
    const input = analysisInput(primary, codeBlock);
    for (const source of Object.keys(primary.input)) {
      const route = (primary.directory + '/' + source).split('/').map(encodeURIComponent).join('/');
      seed.html = seed.html.replaceAll('href="#/' + route + '"',
        'href="#/' + seed.path + '#source-' + encodeURIComponent(source) + '"');
    }
    const entry = '<p>' + link(primary.file, '查看独立用例') + '</p><p class="test-path">' +
      escape(primary.runner) + ' · <code>' + escape(primary.entry) + '</code></p>';
    const files = '<details class="inline-case"><summary>查看实际分析输入</summary><section class="case-body"><p>' +
      escape(primary.intent) + '</p>' + input + '</section></details>';
    seed.html = seed.html.replace(/<h2 id="预期/, match => entry + files + match);
    pages.push(detail(seed, node.id, primary, true, input, codeBlock));

    const groups = new Map();
    for (const test of variants) {
      const key = test.runner + ' · ' + test.entry;
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(inlineCase(test.file, test.name));
      pages.push(detail(seed, node.id, test, false, analysisInput(test, codeBlock), codeBlock));
    }
    const title = '扩散用例（' + variants.length + '）';
    seed.html += '<h2 id="seed-tests">' + title + '</h2>' + ([...groups].map(([key, cases]) =>
      '<details class="entry-index"><summary>' + escape(key) + ' · ' + cases.length + ' 例</summary>' +
      cases.join('') + '</details>').join('') || '<p>暂无扩散用例</p>');
    seed.headings.push({id:'seed-tests', text:title, level:2});
  }
  return {pages, seedNodes};
}
