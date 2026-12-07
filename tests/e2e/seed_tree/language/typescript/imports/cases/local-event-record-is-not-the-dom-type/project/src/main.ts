import type {KeyboardEvent} from "./event.js";
export function run(event: KeyboardEvent): boolean { return event.key === "Enter"; }
