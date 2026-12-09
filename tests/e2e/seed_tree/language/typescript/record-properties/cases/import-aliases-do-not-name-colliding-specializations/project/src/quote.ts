import type { Box as Left } from './first.js';
import type { Box as Right } from './second.js';

export function quote(a: Left<string>, b: Right<string>): string {
    return a.item;
}
