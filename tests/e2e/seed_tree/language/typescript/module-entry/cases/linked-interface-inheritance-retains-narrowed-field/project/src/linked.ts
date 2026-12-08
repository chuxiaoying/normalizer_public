import type { Approved } from "./Contracts";
interface Request extends Approved {
  active: boolean;
}
export function read(input: Request): number {
  return input.amount;
}
