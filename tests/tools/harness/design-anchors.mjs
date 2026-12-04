import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const designReference = /\[ref:(design-[a-z0-9]+(?:-[a-z0-9]+)*)\]/g;
export const designChapters = 'design/chapters';
export const designInlineAnchor = /<span id="(design-[a-z0-9]+(?:-[a-z0-9]+)*)">((?:(?!<\/?span\b)[^\n])+?)<\/span>/g;

export function loadDesignAnchors(root) {
  const anchors = new Map();
  for (const file of readdirSync(join(root, designChapters)).filter(file => file.endsWith('.md')).sort()) {
    const path = designChapters + '/' + file;
    let fence;
    for (const line of readFileSync(join(root, path), 'utf8').split(/\r?\n/)) {
      const delimiter = /^(?: {0,3})(`{3,}|~{3,})(.*)$/.exec(line);
      if (fence) {
        if (delimiter && delimiter[1][0] === fence[0] && delimiter[1].length >= fence.length && !delimiter[2].trim()) fence = undefined;
        continue;
      }
      if (delimiter) {
        fence = delimiter[1];
        continue;
      }
      const excerpts = [...line.matchAll(designInlineAnchor)];
      const remainder = line.replace(designInlineAnchor, '');
      assert.ok(!/<[a-z]+\b[^>]*\bid=["']design-/i.test(remainder),
        'A design anchor must enclose its source text in ' + path + ': ' + line);
      for (const [, id, excerpt] of excerpts) {
        assert.ok(excerpt.trim(), 'Empty design excerpt ' + id + ' in ' + path);
        assert.ok(!anchors.has(id), 'Duplicate design anchor ' + id + ' in ' + path + ' and ' + anchors.get(id));
        anchors.set(id, path);
      }
    }
  }
  return anchors;
}
