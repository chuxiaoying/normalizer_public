/** @N entryState */
const panel = {caption: "", pending: false, finished: false};
export function onClick(ready: boolean): void {
    if (ready) {
        panel.caption = "ready";
    } else {
        panel.pending = true;
    }
    panel.finished = true;
}
