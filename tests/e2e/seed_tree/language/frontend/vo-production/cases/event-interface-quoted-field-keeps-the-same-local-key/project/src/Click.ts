/** @N entryState */
const panel = {count: 0};
interface Request { "quantity": number }
export function onClick(request: Request): void {
    panel.count = request["quantity"];
}
