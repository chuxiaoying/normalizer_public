import type {Item as RowB} from "./left";
import type {Item as RowA} from "./right";

export function run(left: RowB, right: RowA): number {
  return left.count;
}
