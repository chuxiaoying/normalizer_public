/** @N entryState */
const panel = {caption: ""};
type Input = {caption: string | null};
export function onClick(input: Input | null): void {
    panel.caption = null !== input ? (input.caption ?? "未填") : "未填";
}
