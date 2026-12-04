export function total(preview: boolean): string {
    const channel = preview ? "dry-" : "live-";
    const action = preview ? "run" : "post";
    return channel + action;
}
