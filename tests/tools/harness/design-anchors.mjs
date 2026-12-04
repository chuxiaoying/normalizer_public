import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const designReference = /\[ref:(design-[a-z0-9]+(?:-[a-z0-9]+)*)\]/g;
export const designChapters = 'design/chapters';
export const designAnchorLine = /^<a id="(design-[a-z0-9]+(?:-[a-z0-9]+)*)"><\/a>[ \t]*$/;

export const designInlineAnchor = /<a id="(design-[a-z0-9]+(?:-[a-z0-9]+)*)">([^\n]+?)<\/a>/g;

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
      const block = designAnchorLine.exec(line);
      const inline = [...line.matchAll(designInlineAnchor)];
      assert.ok(!line.startsWith('<a id="design-') || block || inline.length,
        'Invalid design anchor in ' + path + ': ' + line);
      for (const [, id] of block ? [block] : inline) {
        assert.ok(!anchors.has(id), 'Duplicate design anchor ' + id + ' in ' + path + ' and ' + anchors.get(id));
        anchors.set(id, path);
      }
    }
  }
  return anchors;
}
