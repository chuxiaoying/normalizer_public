// Private evidence handed to the public CLI renderer, not a second public protocol.
export class DiagnosticFailure extends Error {
  constructor(code, message, {location, target, toolCode} = {}) {
    super(message);
    this.code = code;
    this.location = location;
    this.target = target;
    this.toolCode = toolCode;
  }
}

class PanicFailure extends Error {
  constructor(panic_kind, message, {location, target, code, toolCode} = {}) {
    super(message);
    this.panic_kind = panic_kind;
    this.code = code;
    this.toolCode = toolCode;
    this.location = location;
    this.target = target;
  }
}

function stop(kind, message, context) {
  throw new PanicFailure(kind, message, context);
}

// Rust and Node hand the same evidence to the sole public renderer.
// Neither producer chooses the public diagnostic code.
export const panic = Object.freeze({
  unreachable: stop.bind(null, 'UNREACHABLE'),
  capacity: (message, context) => stop('CAPACITY', message, context),
  unexpected: stop.bind(null, 'UNEXPECTED'),
  unsupportedAny: (message, context) => stop('NOT_SUPPORT', message, {...context, code: 'NORM-TS-ANY'}),
});

export function expectCondition(condition, reason) {
  if (!condition) { panic.unexpected(reason); }
}

export function expectValue(value, reason) {
  if (value == null) { panic.unexpected(reason); }
  return value;
}

const inputIo = new Set(['ENOENT', 'EACCES', 'ENOTDIR', 'EISDIR', 'ENOSPC', 'EPERM']);

export function reportFailure(error) {
  if (error instanceof PanicFailure) {
    const {panic_kind, message, location, target, code, toolCode: tool_code} = error;
    process.stderr.write('@normalizer-diagnostic ' + JSON.stringify({panic_kind, message, location, target, code, tool_code}) + '\n');
    return;
  }
  let diagnostic = error;
  if (!(error instanceof DiagnosticFailure) && inputIo.has(error?.code)) {
    const temporary = ['mkdtemp', 'unlink', 'rmdir'].includes(error.syscall);
    diagnostic = new DiagnosticFailure(temporary ? 'NORM-TEMP-IO' : 'NORM-INPUT-IO', error.message,
      {location: error.path});
  }
  if (diagnostic instanceof DiagnosticFailure) {
    const {code, message, location, target, toolCode: tool_code} = diagnostic;
    process.stderr.write('@normalizer-diagnostic ' + JSON.stringify({code, message, location, target, tool_code}) + '\n');
  } else {
    // Transitional bridge for stage diagnostics that predate typed evidence.
    const message = error?.message;
    if (message == null) {
      return reportFailure(new PanicFailure('UNEXPECTED', "coverage blind spot: diagnostics/internal.mjs:54:48"));
    }
    process.stderr.write(String(message) + '\n');
  }
}
