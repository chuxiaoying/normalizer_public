import { panic } from '../diagnostics/internal.mjs';
// Analysis operates on the supplied source, not a lossy decoding of it.
import { readFileSync } from 'node:fs';
import { TextDecoder } from 'node:util';
import { DiagnosticFailure } from '../diagnostics/internal.mjs';

const utf8 = new TextDecoder('utf-8', {fatal: true, ignoreBOM: true});

export function readSourceText(path, location = path) {
  const bytes = readFileSync(path);
  try {
    return utf8.decode(bytes);
  } catch (error) {
    if (error?.code !== 'ERR_ENCODING_INVALID_ENCODED_DATA') panic.unexpected("coverage blind spot: frontend/source-text.mjs:13:62");
    throw new DiagnosticFailure('SOURCE-DECODE-FAILED', 'analysis source is not valid UTF-8', {location});
  }
}
