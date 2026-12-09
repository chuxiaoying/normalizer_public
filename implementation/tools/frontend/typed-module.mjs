import { DiagnosticFailure, expectCondition, panic } from '../diagnostics/internal.mjs';
// The typed standalone syntactic and type-checking gate shared by .ts shapes.
import ts from 'typescript';
import {lstatSync} from 'node:fs';
import {basename, dirname, resolve} from 'node:path';
import {projectSources} from './project-source.mjs';
import {readSourceText} from './source-text.mjs';
import {definedModuleExport, parseSourceModule} from './source-syntax.mjs';
import {localDirectives} from './local-directives.mjs';
import {rejectAny, rejectCompilerDiagnostic, rejectDirective, rejectImport} from './ts-diagnostics.mjs';
import {isOfficialModuleImport, isOfficialNamespaceImport, invalidOfficialImport, officialModulePath, officialDeclaration} from './standard-library.mjs';

export const failTypedModule = message => { throw new Error('[NORM-TS-MODULE] ' + message); };
export const typedIdentifier = x => typeof x === 'string' && /^[A-Za-z_][A-Za-z0-9_]*$/.test(x) && x !== 'undefined';

export function typedModuleAst(source, physicalPath, entry) {
  const sf = parseSourceModule(physicalPath, source);
  const fn = definedModuleExport(sf, entry, failTypedModule);
  localDirectives(sf, sf).requireConsumed();
  return {sf, fn};
}

export function typedParameterNames(fn) {
  return fn.parameters.map(param => param.name.text);
}

export function isCompilerLibrary(file, directory) {
  return dirname(file) === directory && /^lib(?:[.][a-z0-9-]+)*[.]d[.]ts$/.test(basename(file));
}

export function libraryDeclaration(declaration) {
  const file = declaration?.getSourceFile();
  return file?.isDeclarationFile && isCompilerLibrary(file.fileName, dirname(file.fileName));
}

// A caller may supply a typed receiver without supplying its implementation.
export function callableInput(parameter, checker, valueDomain) {
  if (!checker) panic.unexpected('a checked callable input requires its TypeScript checker');
  const type = checker.getTypeAtLocation(parameter.name);
  if (!(type.flags & ts.TypeFlags.Object) || type.getSymbol()?.declarations?.some(libraryDeclaration)) return false;
  let hasCall = false;
  for (const member of checker.getPropertiesOfType(type)) {
    const memberType = checker.getTypeOfSymbolAtLocation(member, parameter.name);
    if (checker.getSignaturesOfType(memberType, ts.SignatureKind.Call).length) hasCall = true;
    else if (!valueDomain(memberType)) return false;
  }
  return hasCall;
}

// ECMAScript declarations supply language types, not runtime implementations.
// Do not let the compiler inject browser/worker declarations by default.
export const analysisCompilerOptions = {
  strict: true, noEmit: true, types: [], target: ts.ScriptTarget.ES2022, lib: ['lib.es2022.d.ts'],
};

// An analysis project may select exact optional-field semantics. No other
// tsconfig option, inherited config, file list or library is applied.
export function projectTypeScriptOptions(root) {
  const location = 'tsconfig.json';
  const fail = detail => { throw new DiagnosticFailure('NORM-TS-TYPECHECK', detail, {location}); };
  let stat;
  try {
    stat = lstatSync(resolve(root, location));
  } catch (error) {
    if (error.code === 'ENOENT') return {};
    throw error;
  }
  if (!stat.isFile()) fail('prepared tsconfig.json must be a regular file (not a link)');
  if (stat.size > 128 * 1024) panic.capacity('prepared TypeScript config exceeds 128 KiB', {location});
  const source = projectSources(root)(location);
  const parsed = ts.parseConfigFileTextToJson(location, readSourceText(source.path, location));
  if (parsed.error) rejectCompilerDiagnostic(parsed.error, {label: location});
  const config = parsed.config;
  const isObject = value => value !== null && typeof value === 'object' && !Array.isArray(value);
  if (!isObject(config) || (Object.hasOwn(config, 'compilerOptions') && !isObject(config.compilerOptions)))
    fail('prepared tsconfig.json and its compilerOptions must be objects');
  const options = config.compilerOptions ?? {};
  if (!Object.hasOwn(options, 'exactOptionalPropertyTypes')) return {};
  const exactOptionalPropertyTypes = options.exactOptionalPropertyTypes;
  if (typeof exactOptionalPropertyTypes !== 'boolean')
    fail('compilerOptions.exactOptionalPropertyTypes must be a boolean');
  return {exactOptionalPropertyTypes};
}

export function typeScriptProgram(physicalPath, sf, fail = failTypedModule, {
  allowOfficial = false, exactOptionalPropertyTypes = false, sourceLabel,
} = {}) {
  checkTypeScriptDirectives(sf);
  checkExplicitAny(sf);
  checkNoRuntimeModuleLoading(sf, sourceLabel);
  let hasImport = false, hasOfficial = false;
  const inspect = node => {
    if (isOfficialModuleImport(node) && !isOfficialNamespaceImport(node)) {
      rejectImport(invalidOfficialImport, sf, node.getStart(sf), sourceLabel);
    }
    if (allowOfficial && isOfficialNamespaceImport(node)) {
      hasOfficial = true;
      return;
    }
    if (ts.isImportTypeNode(node) || node.kind === ts.SyntaxKind.ImportKeyword) hasImport = true;
    ts.forEachChild(node, inspect);
  };
  inspect(sf);
  if (hasImport) fail('[NORM-IMPORT] typed module cannot import outside declarations');
  const options = {...analysisCompilerOptions, exactOptionalPropertyTypes, noResolve: true};
  const host = ts.createCompilerHost(options);
  const readBuiltin = host.getSourceFile.bind(host);
  const library = dirname(host.getDefaultLibFileName(options));
  host.getSourceFile = (name, ...args) => {
    if (name === physicalPath) return sf;
    if (hasOfficial && name === officialModulePath) return officialDeclaration();
    if (isCompilerLibrary(name, library)) return readBuiltin(name, ...args);
  };
  if (hasOfficial) host.resolveModuleNames = names => names.map(name => {
    expectCondition(name === '@normalizer/stdlib', 'unexpected module in official resolver');
    return {resolvedFileName: officialModulePath, extension: ts.Extension.Dts, isExternalLibraryImport: true};
  });
  const checked = ts.createProgram(hasOfficial ? [physicalPath, officialModulePath] : [physicalPath], options, host);
  const errors = [...checked.getSyntacticDiagnostics(), ...checked.getSemanticDiagnostics()];
  return { checker: checked.getTypeChecker(), errors };
}

export function checkExplicitAny(sf, label) {
  const inspect = node => {
    if (node.kind === ts.SyntaxKind.AnyKeyword) {
      rejectAny('explicit any is not an admitted analysis type', sf, node.getStart(sf), label);
    }
    ts.forEachChild(node, inspect);
  };
  inspect(sf);
}

export function checkTypeScriptDirectives(sf, label) {
  if (sf.checkJsDirective?.enabled === false || sf.commentDirectives?.length) {
    rejectDirective('TypeScript checking directives cannot disable or suppress the strict preflight', sf,
      sf.checkJsDirective?.pos ?? sf.commentDirectives?.[0]?.range.pos, label);
  }
  const reference = sf.referencedFiles[0] ?? sf.typeReferenceDirectives[0] ?? sf.libReferenceDirectives[0];
  if (reference || sf.hasNoDefaultLib) {
    rejectDirective('compiler reference directives are not scoped module imports', sf, reference?.pos, label);
  }
}

export function assertTypeScript(sf, checker, errors, label) {
  if (errors.length) rejectCompilerDiagnostic(errors[0], {label});
  assertNoResolvedAny(sf, checker, label);
}

// Both the entry file and each linked dependency are checked before building
// the closed compiler graph. Even a literal import() invokes runtime loading.
export function checkNoRuntimeModuleLoading(sf, label) {
  const visit = node => {
    if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) {
      rejectImport('runtime module loading through import() is outside closed TypeScript source admission',
        sf, node.getStart(sf), label);
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
}

// strict/noImplicitAny alone permits dynamic types originating in the
// standard library (e.g. JSON.parse or the default of Array<T>).
function assertNoResolvedAny(sf, checker, label) {
  const visited = new Set();
  const hasAny = type => {
    if (type.flags & ts.TypeFlags.Any) return true;
    if (visited.has(type)) return false;
    visited.add(type);
    if (type.isUnionOrIntersection() && type.types.some(hasAny)) return true;
    if (type.aliasTypeArguments?.some(hasAny)) return true;
    if (!(type.flags & ts.TypeFlags.Object)) return false;
    if (type.objectFlags & ts.ObjectFlags.Reference && checker.getTypeArguments(type).some(hasAny)) return true;

    // A source-defined data field's resolved type is part of the supplied
    // value contract, even if the current method does not read that field.
    // Don't sweep unused methods on compiler-library prototypes.
    const sourceDeclaration = declarations => declarations?.find(declaration => !declaration.getSourceFile().isDeclarationFile);
    for (const property of checker.getPropertiesOfType(type)) {
      if (!(property.flags & (ts.SymbolFlags.Property | ts.SymbolFlags.GetAccessor | ts.SymbolFlags.SetAccessor))) continue;
      const declaration = sourceDeclaration(property.declarations);
      if (declaration && hasAny(checker.getTypeOfSymbolAtLocation(property, declaration))) panic.unexpected("coverage blind spot: frontend/typed-module.mjs:125:92");
    }
    return checker.getIndexInfosOfType(type).some(index =>
      index.declaration && !index.declaration.getSourceFile().isDeclarationFile && hasAny(index.type));
  };
  const inspect = node => {
    const constAssertion = ts.isTypeReferenceNode(node) && ts.isIdentifier(node.typeName)
      && node.typeName.text === 'const' && (ts.isAsExpression(node.parent) || ts.isTypeAssertionExpression(node.parent));
    if (constAssertion) return;
    const binding = (ts.isVariableDeclaration(node) || ts.isParameter(node) || ts.isBindingElement(node))
      && ts.isIdentifier(node.name) ? node.name : undefined;
    const observed = binding ?? (ts.isExpressionNode(node) || ts.isTypeNode(node) ? node : undefined);
    // The tuple/object binding pattern itself is syntax, not a typed value.
    // Its individual binding elements and initializer are visited separately.
    if (observed && hasAny(checker.getTypeAtLocation(observed))) {
      rejectAny('resolved any is not an admitted analysis type', sf, observed.getStart(sf), label);
    }
    ts.forEachChild(node, inspect);
  };
  inspect(sf);
}

export function checkedTypeScript(physicalPath, sf, fail = failTypedModule, options) {
  const { checker, errors } = typeScriptProgram(physicalPath, sf, fail, options);
  assertTypeScript(sf, checker, errors);
  return checker;
}
