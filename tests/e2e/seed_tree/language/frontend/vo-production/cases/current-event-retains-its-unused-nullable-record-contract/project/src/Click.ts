/** @N entryState */
const counter = {count: 0};
interface Detail { quantity: number }
interface Request { detail: Detail | null }
export function onClick(request: Request): void {
  counter.count = 5;
}
