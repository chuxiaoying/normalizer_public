import { execFileSync, spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import ts from '../../implementation/tools/frontend/node_modules/typescript/lib/typescript.js';

const [scanner] = process.argv.slice(2);
if (!scanner) throw new Error('Usage: node no-unit-tests.mjs /path/to/coverage-source-scan');

const e2eRunner = 'tests/e2e/business_examples.test.mjs';
const e2eDiagnostics = 'tests/e2e/cli-diagnostics.mjs';
// Registered fixtures and their manifests are CLI input checked by the E2E loader.
const paths = execFileSync('git', ['ls-files', '-z', '--', ':(exclude,top,glob)tests/seeds/primary/**/original/**',
  ':(exclude,top,glob)tests/seeds/primary/**/cases/**'],
  { encoding: 'utf8' }).split('\0').filter(Boolean);
const scriptFile = /\.[cm]?[jt]sx?$/;
const testDirectory = /(?:^|\/)(?:__tests__|unit[-_]?tests?|tests?)\//i;
const testFramework = /^(?:node:test|bun:test|vitest|@jest\/[^/]+|jest|mocha|ava|tape|tap|uvu|@playwright\/test|@testing-library\/[^/]+)(?:\/|$)/;
const violations = [];
const rustPaths = [];
const manifests = [];

function checkScript(path, source) {
  const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest, true);
  function report(node, reason) {
    const { line } = file.getLineAndCharacterOfPosition(node.getStart(file));
    violations.push(`${path}:${line + 1}：${reason}`);
  }
  function visit(node) {
    let specifier;
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) {
      specifier = node.moduleSpecifier;
    } else if (ts.isExternalModuleReference(node)) {
      specifier = node.expression;
    } else if (ts.isCallExpression(node)) {
      const callee = node.expression;
      if (callee.kind === ts.SyntaxKind.ImportKeyword || (ts.isIdentifier(callee) && callee.text === 'require')) {
        specifier = node.arguments[0];
      }
      const target = ts.isPropertyAccessExpression(callee) ? callee.expression : callee;
      const title = node.arguments[0];
      if (path !== e2eRunner && path !== e2eDiagnostics && ts.isIdentifier(target)
          && /^(?:describe|it|test|suite)$/.test(target.text)
          && title && ts.isStringLiteralLike(title)
          && node.arguments.some(arg => ts.isArrowFunction(arg) || ts.isFunctionExpression(arg))) {
        report(node, '只有正式 E2E 入口可以注册测试');
      }
    }
    if (specifier && ts.isStringLiteralLike(specifier) && testFramework.test(specifier.text)
        && !(path === e2eRunner && specifier.text === 'node:test')) {
      report(specifier, `测试执行器 ${specifier.text} 未接入正式 E2E`);
    }
    ts.forEachChild(node, visit);
  }
  visit(file);
}

for (const path of paths) {
  const relative = path.replace(/^tests\//, '');
  const name = path.split('/').at(-1);
  const source = scriptFile.test(name) || /\.(?:rs|py|java|sh|feature)$/.test(name);
  const testPath = (source && testDirectory.test(relative))
      || /(?:\.test|[-_]test|\.spec)\.[cm]?[jt]sx?$/.test(name)
      || /^(?:test_.*|test|.*_test)\.py$/.test(name)
      || /^(?:Test.*|.*Tests?)\.java$/.test(name)
      || (source && path.startsWith('tests/') && !/^tests\/(?:e2e|regression|practice|seeds)\//.test(path));
  if (path !== e2eRunner && testPath) {
    violations.push(`${path}：发现正式 E2E 之外的测试路径`);
    continue;
  }
  if (name.endsWith('.rs')) {
    rustPaths.push(path);
  } else if (name === 'Cargo.toml') {
    manifests.push(path);
  } else if (scriptFile.test(name)) {
    checkScript(path, readFileSync(path, 'utf8'));
  } else if (name === 'package.json') {
    const { scripts, dependencies, devDependencies, optionalDependencies } = JSON.parse(readFileSync(path, 'utf8'));
    for (const key of Object.keys({ ...dependencies, ...devDependencies, ...optionalDependencies })) {
      if (testFramework.test(key)) violations.push(`${path}：测试执行器依赖 ${key}`);
    }
    for (const [key, command] of Object.entries(scripts ?? {})) {
      if (/^(?:pre|post)?test(?:[:_-]|$)/.test(key) || /\bnode\s+--test(?:\s|$)/.test(command)) {
        violations.push(`${path}：独立 npm 测试入口 ${key}`);
      }
    }
  } else if (name.endsWith('.py') && /^\s*(?:from|import)\s+(?:pytest|unittest|doctest)\b/m.test(readFileSync(path, 'utf8'))) {
    violations.push(`${path}：发现 Python 测试执行器导入`);
  } else if (name.endsWith('.java') && /^\s*(?:import\s+(?:static\s+)?|@)(?:org\.(?:junit|testng)|junit\.framework)\./m.test(readFileSync(path, 'utf8'))) {
    violations.push(`${path}：发现 Java 测试执行器引用`);
  }
}

const cargoPackages = new Set();
for (const manifest of manifests) {
  const absolute = `${process.cwd()}/${manifest}`;
  if (cargoPackages.has(absolute)) continue;
  const cargo = JSON.parse(execFileSync('cargo', [
    'metadata', '--locked', '--offline', '--no-deps', '--format-version', '1', '--manifest-path', manifest,
  ], { encoding: 'utf8' }));
  for (const pkg of cargo.packages) {
    cargoPackages.add(pkg.manifest_path);
    for (const target of pkg.targets) {
      if (target.kind.includes('test')) violations.push(`${pkg.manifest_path}：发现 Cargo 测试目标 ${target.name}`);
    }
  }
}

const checked = spawnSync(scanner, ['--check-no-unit-tests', ...rustPaths], { stdio: 'inherit' });
if (checked.error) throw checked.error;
for (const violation of violations) console.error(violation);
if (checked.status !== 0 || violations.length) {
  console.error('仓库的自动化测试须通过正式 CLI E2E 登记和执行。');
  process.exitCode = 1;
} else {
  console.log('禁止单测检查通过。');
}
