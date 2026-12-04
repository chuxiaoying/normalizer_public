import YAML from 'yaml';
import { expansionReference } from '../../tests/tools/harness/catalog.mjs';

function escape(value) {
  return String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;').replaceAll('"', '&quot;');
}

function link(path, text, anchor = '', id = '') {
  const route = path.split('/').map(encodeURIComponent).join('/');
  return '<a' + (id ? ' id="' + escape(id) + '"' : '') + ' href="#/' + escape(route) + (anchor ? '#' + encodeURIComponent(anchor) : '') + '">' + escape(text) + '</a>';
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
  const headings = [{id:'input',text:'输入',level:2},{id:'outcome',text:outcome,level:2}];
  const context = '<nav class="seed-links">' + link(seed.path, '返回种子详情') + '</nav>';
  const citations = new Map();
  const citedIntent = primary ? escape(test.intent) : escape(test.intent).replace(expansionReference, (_, id) => {
    const first = !citations.has(id);
    if (first) citations.set(id, citations.size + 1);
    return link(seed.path, '[' + citations.get(id) + ']', id, first ? 'cite-' + id : '');
  });
  const html = context + '<h1>' + escape(title) + '</h1><section><p>' + citedIntent +
    '</p><p class="test-path">' + label + ' · ' + escape(test.runner) + ' · <code>' + escape(test.entry) +
    '</code></p><h2 id="input">输入</h2>' + input +
    '<h2 id="outcome">' + outcome + '</h2>' + codeBlock(YAML.stringify(test.reject ?? test.expected, {lineWidth:0}), 'yaml') + '</section>';
  const references = [...citations.keys()].map(id => [seed.path, id]);
  return {path:test.file, references, group:'测试用例', title, html, headings, seedNode:nodeId, intent:primary ? test.intent : test.intent.replace(/ (\[ref:exp-\d+\])/g, '$1').replace(expansionReference, '')};
}

export function attachTestPages(pages, seedTests, seedNodes, codeBlock, compareSeedSource) {
  const byPath = new Map(pages.map(page => [page.path, page]));
  for (const node of seedNodes) {
    if (!node.path) continue;
    const seed = byPath.get(node.path);
    const {primary, variants} = seedTests.get(node.path);
    seed.seedNode = node.id;
    const input = analysisInput(primary, codeBlock);
    if (primary.preprocessing) {
      const entry = '<p class="test-path">入口 <code>' + escape(primary.entry) + '</code></p>';
      const patch = compareSeedSource(primary);
      const prepared = patch
        ? codeBlock(patch, 'diff') + '<details class="inline-case"><summary>完整分析输入</summary>' + input + '</details>'
        : input;
      seed.html = seed.html.replace(/<h2 id="预期/, match => entry + prepared + match);
    }
    pages.push(detail(seed, node.id, primary, true, input, codeBlock));

    for (const test of variants) {
      pages.push(detail(seed, node.id, test, false, analysisInput(test, codeBlock), codeBlock));
    }
    seed.casePaths = variants.map(test => test.file);
  }
  return {pages, seedNodes};
}
