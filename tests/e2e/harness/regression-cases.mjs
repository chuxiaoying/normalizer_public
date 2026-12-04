import { diagnosticCases } from '../cli-diagnostics.mjs';
import { loadFixtureEntries } from './fixtures.mjs';
import { loadJavaSyntaxCoverage } from './java-syntax-coverage.mjs';

export function regressionCases(root) {
  const entries = [...loadFixtureEntries(root)];
  loadJavaSyntaxCoverage(root, entries);
  const business = entries.flatMap(({ seedId, entryKey, scene, language, cases }) =>
    cases.map(fixture => ({
      title: [seedId, entryKey, fixture.name].join(' / '),
      file: fixture.file,
      language: scene || language,
      intended: fixture.reject ? '拒绝' : '成功',
      sourceLanguage: language,
      scene,
      fixture,
    })));
  const applicable = diagnosticCases.filter(item => item.applicable);
  const unavailable = diagnosticCases.filter(item => !item.applicable).map(item => item.title);
  const all = [...business, ...applicable];
  const selection = process.env.NORMALIZER_E2E_CASE;
  const selected = selection ? all.filter(item => item.title === selection || item.file === selection) : all;
  if (selection && selected.length !== 1) {
    throw new Error(`--case 匹配 ${selected.length} 例，请给出唯一完整标题或 case.yaml 路径`);
  }
  return { selected, unavailable };
}
