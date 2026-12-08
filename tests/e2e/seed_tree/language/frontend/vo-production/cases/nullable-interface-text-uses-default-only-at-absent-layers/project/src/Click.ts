/** @N entryState */
const panel = {caption: ""};
interface Input {
    caption: string | null;
}
export function onClick(input: Input | null): void {
    panel.caption = input?.[("caption")] ?? "未填";
}
