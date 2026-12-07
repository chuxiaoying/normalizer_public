/** @N entryState */
const panel = {display: 0, audit: 0};
export function onClick(requested: number): void {
    const {units: display, "scale": audit} = {scale: 7, units: requested};
    panel.display = display;
    panel.audit = audit;
}
