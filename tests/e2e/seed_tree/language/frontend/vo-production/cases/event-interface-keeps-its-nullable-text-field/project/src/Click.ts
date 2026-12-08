/** @N entryState */
const panel: {caption: string | null} = {caption: null};
interface Request { caption: string | null }
export function onClick(request: Request): void {
    panel.caption = request.caption;
}
