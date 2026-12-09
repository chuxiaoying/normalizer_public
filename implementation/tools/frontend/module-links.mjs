import { DiagnosticFailure, panic } from '../diagnostics/internal.mjs';
import { readSourceText } from './source-text.mjs';
// Compile only a proven graph of project-owned, executable TypeScript modules.
// The host does not resolve arbitrary packages, run decorators/initializers,
// or invent declaration stubs for a missing import.
import { dirname, posix } from 'node:path';
import ts from 'typescript';
import { isLocalExportList, parseSourceModule, unwrapParens } from './source-syntax.mjs';
import { analysisCompilerOptions, assertTypeScript, checkExplicitAny, checkTypeScriptDirectives, isCompilerLibrary } from './typed-module.mjs';
import { localDirectives } from './local-directives.mjs';
import { rejectCompilerDiagnostic, rejectImport } from './ts-diagnostics.mjs';
import {isOfficialModuleImport, isOfficialNamespaceImport, invalidOfficialImport, officialModulePath, officialDeclaration} from './standard-library.mjs';

const relative = specifier => specifier.startsWith('./') || specifier.startsWith('../');
const immutableArrows = node => ts.isVariableStatement(node)
  && (node.declarationList.flags & ts.NodeFlags.BlockScoped) === ts.NodeFlags.Const
  && node.declarationList.declarations.every(decl => ts.isIdentifier(decl.name)
    && decl.initializer && ts.isArrowFunction(unwrapParens(decl.initializer)));
const ordinaryDeclaration = node => ts.isImportDeclaration(node) || ts.isFunctionDeclaration(node)
  || ts.isTypeAliasDeclaration(node) || ts.isInterfaceDeclaration(node) || isLocalExportList(node)
  || immutableArrows(node);

export function hasProjectImports(source, file) {
  const sf = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  return sf.statements.some(st => ts.isImportDeclaration(st) && ts.isStringLiteral(st.moduleSpecifier)
    && relative(st.moduleSpecifier.text));
}

export function checkedProjectModules(entry, projectSource, fail, {rootReceiver = false, exactOptionalPropertyTypes = false} = {}) {
  const modules = new Map();
  const paths = new Map();
  let hasOfficial = false;
  const diagnostic = (record, node, reason) => {
    const start = record.ast.getLineAndCharacterOfPosition(node.getStart(record.ast));
    fail(`${record.name}:${start.line + 1}:${start.character + 1}: ${reason}`);
  };

  function add(input) {
    if (modules.has(input.declared)) return;
    if (paths.has(input.path)) fail('ambiguous project module alias: ' + input.name);
    if (modules.size >= 128) panic.capacity('project module graph budget exceeded at ' + input.name, {location: input.name});
    paths.set(input.path, input.name);
    const source = readSourceText(input.path, input.name);
    const ast = parseSourceModule(input.declared, source, input.name);
    if (!rootReceiver || input.declared !== entry.declared) {
      localDirectives(ast, ast).requireConsumed(line =>
        fail(`${input.name}:${line}: linked scalar modules do not admit @normalizer-ir directives`));
    }
    const record = {...input, ast, dependencies: new Map(), runtimeDependencies: new Set()};
    modules.set(input.declared, record);
    checkTypeScriptDirectives(ast, input.name);
    checkExplicitAny(ast, input.name);
    for (const st of ast.statements) {
      if (!ordinaryDeclaration(st) && !(rootReceiver && input.declared === entry.declared && ts.isVariableStatement(st))) diagnostic(record, st, 'linked modules require closed declarations without executable initialization');
      if (!ts.isImportDeclaration(st)) continue;
      const specifier = ts.isStringLiteral(st.moduleSpecifier) && st.moduleSpecifier.text;
      if (isOfficialModuleImport(st) && !isOfficialNamespaceImport(st))
        rejectImport(invalidOfficialImport, ast, st.getStart(ast), input.name);
      if (isOfficialNamespaceImport(st)) {
        record.dependencies.set(specifier, officialModulePath);
        hasOfficial = true;
        continue;
      }
      if (!specifier || !relative(specifier) || /[\\:%?#\0]/.test(specifier)) {
        rejectImport('linked module import must name an executable relative project source', ast, st.getStart(ast), input.name);
      }
      const clause = st.importClause;
      const named = clause?.namedBindings;
      if (!clause || (named && !ts.isNamedImports(named))
          || (!clause.name && (!named || !named.elements.length))) {
        rejectImport('linked modules require explicit named or default bindings, not side-effect imports', ast, st.getStart(ast), input.name);
      }
      const sourcePath = posix.normalize(posix.join(posix.dirname(input.name), specifier));
      if (sourcePath === '..' || sourcePath.startsWith('../')) diagnostic(record, st, '[NORM-IMPORT] relative import escapes the project root');
      let targetPath = sourcePath.replace(/\.js$/, '.ts');
      if (!posix.extname(sourcePath) && /[^/.]$/.test(specifier)) targetPath += '.ts';
      if (!targetPath.endsWith('.ts') || targetPath.endsWith('.d.ts')) {
        diagnostic(record, st, '[NORM-IMPORT] relative import must resolve to an executable .ts source');
      }
      let dependency;
      try { dependency = projectSource(targetPath); }
      catch (error) {
        if (error instanceof DiagnosticFailure) throw error;
        diagnostic(record, st, error.code === 'ENOENT' ? 'relative source ' + specifier + ' is missing'
          : 'relative source ' + specifier + ': ' + error.message);
      }
      if (!dependency.path.endsWith('.ts') || dependency.path.endsWith('.d.ts')) {
        diagnostic(record, st, '[NORM-IMPORT] relative import must resolve to an executable .ts source');
      }
      record.dependencies.set(specifier, dependency.declared);
      if (!clause.isTypeOnly) record.runtimeDependencies.add(dependency.declared);
      add(dependency);
    }
  }

  add(entry);

  const visiting = new Set();
  const checked = new Set();
  function checkRuntimeGraph(record) {
    if (visiting.has(record.declared)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-links.mjs:101:40"); }
    if (checked.has(record.declared)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-links.mjs:102:39"); }
    visiting.add(record.declared);
    for (const dependency of record.runtimeDependencies) checkRuntimeGraph(modules.get(dependency));
    visiting.delete(record.declared);
    checked.add(record.declared);
  }
  checkRuntimeGraph(modules.get(entry.declared));
  const options = {...analysisCompilerOptions, exactOptionalPropertyTypes,
    module: ts.ModuleKind.ESNext, allowImportingTsExtensions: true, allowSyntheticDefaultImports: false};
  const host = ts.createCompilerHost(options);
  const builtinSource = host.getSourceFile.bind(host);
  const library = dirname(host.getDefaultLibFileName(options));
  host.getSourceFile = (file, ...rest) => {
    if (hasOfficial && file === officialModulePath) return officialDeclaration();
    const known = modules.get(file);
    if (known) return known.ast;
    if (isCompilerLibrary(file, library)) return builtinSource(file, ...rest);
  };
  host.resolveModuleNames = (specifiers, file) => specifiers.map(specifier => {
    const resolvedFileName = modules.get(file)?.dependencies.get(specifier);
    return resolvedFileName && (resolvedFileName === officialModulePath
      ? {resolvedFileName, extension: ts.Extension.Dts, isExternalLibraryImport: true}
      : {resolvedFileName, extension: ts.Extension.Ts});
  });
  const program = ts.createProgram([...modules.keys()], options, host);
  const checker = program.getTypeChecker();
  const errors = [...program.getSyntacticDiagnostics(), ...program.getSemanticDiagnostics()];
  if (errors.length) {
    const [error] = errors;
    rejectCompilerDiagnostic(error, {label: modules.get(error.file?.fileName)?.name});
  }
  for (const record of modules.values()) assertTypeScript(record.ast, checker, [], reason => panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-links.mjs:133:94"), record.name);

  // The only caller narrows to a plain identifier before trying linked lookup.
  function helper(node) {
    let binding = checker.getSymbolAtLocation(node);
    if (binding?.flags & ts.SymbolFlags.Alias) binding = checker.getAliasedSymbol(binding);
    const declaration = binding?.valueDeclaration;
    const origin = declaration && modules.get(declaration.getSourceFile().fileName);
    if (origin && ts.isFunctionDeclaration(declaration) && declaration.parent === origin.ast && declaration.body) {
      return {declaration, origin};
    }
    if (origin && ts.isVariableDeclaration(declaration)
        && declaration.parent.parent.parent === origin.ast && immutableArrows(declaration.parent.parent)) {
      return {declaration: unwrapParens(declaration.initializer), origin, name: declaration.name.text};
    }
  }

  return {ast: modules.get(entry.declared).ast, helper, checker, hasOfficial, sourceLabel: ast => modules.get(ast.fileName)?.name};
}
