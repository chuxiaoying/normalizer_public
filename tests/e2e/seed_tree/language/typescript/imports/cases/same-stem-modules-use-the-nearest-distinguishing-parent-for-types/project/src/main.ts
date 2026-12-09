import type {Item as RequestedRow} from "./east/rows";
import type {Item as DisplayRow} from "./west/rows";

export function run(left: RequestedRow, right: DisplayRow): number {
  return left.count;
}
