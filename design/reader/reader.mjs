import { randomUUID } from 'node:crypto';
import { readFile, realpath, rename, rm, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { loadContent } from './content.mjs';

const appDir = await realpath(fileURLToPath(new URL('.', import.meta.url)));
const root = await realpath(resolve(appDir, '../..'));

async function renderPage() {
  const [template, css, js, content] = await Promise.all([
    readFile(join(appDir, 'index.html'), 'utf8'),
    readFile(join(appDir, 'reader.css'), 'utf8'),
    readFile(join(appDir, 'reader.js'), 'utf8'),
    loadContent(root),
  ]);
  for (const page of content.pages) {
    page.html = page.html.replace(/\s(href|src)="\/source\/([^"#?]*)([^"]*)"/g, (_, attribute, path, suffix) =>
      ` ${attribute}="${pathToFileURL(join(root, decodeURIComponent(path))).href}${suffix}"`);
  }
  const json = JSON.stringify(content).replaceAll('<', '\\u003c');
  return template
    .replace('<link rel="stylesheet" href="reader.css">', () => `<style>${css}</style>`)
    .replace('<script src="reader.js" defer></script>', () => `<script>${js}</script>`)
    .replace('__READER_DATA__', () => json);
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === '--lint') {
  const {pages, seedNodes, linkErrors, designReferenceErrors, missingDesignReferences} = await loadContent(root, {checkLinks: true});
  const byPath = new Map(pages.map(page => [page.path, page]));
  const missing = seedNodes.filter(node => node.path).flatMap(node => {
    const seed = byPath.get(node.path);
    const cited = new Set(Object.values(seed.citedBy ?? {}).flat());
    return seed.casePaths.filter(path => !cited.has(path));
  });
  for (const path of missing) console.error(path + '：测试意图缺少扩散锚点引用');
  console.log('缺少扩散引用的用例：' + missing.length);
  for (const error of linkErrors) console.error(error);
  console.log('失效的本地链接：' + linkErrors.length);
  for (const error of designReferenceErrors) console.error(error);
  console.log('失效的设计引用：' + designReferenceErrors.length);
  for (const path of missingDesignReferences) console.warn('⚠️ 设计锚点待裁决 ' + path);
  console.log('缺少设计引用的种子：' + missingDesignReferences.length);
  process.exitCode = missing.length || linkErrors.length || designReferenceErrors.length || missingDesignReferences.length ? 1 : 0;
} else {
  if (args.length && (args.length !== 2 || args[0] !== '--export')) {
    throw new Error('用法：node reader.mjs [--lint | --export 输出文件.html]');
  }
  const output = args.length ? resolve(args[1]) : join(appDir, '设计九章与种子树.html');
  const html = await renderPage();
  const temp = output + '.' + randomUUID() + '.tmp';
  try {
    await writeFile(temp, html, { flag: 'wx' });
    await rename(temp, output);
  } finally {
    await rm(temp, { force: true });
  }
  console.log(output);
}
