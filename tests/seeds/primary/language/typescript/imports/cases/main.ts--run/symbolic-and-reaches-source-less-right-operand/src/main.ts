export function run(text: string, enabled: boolean): boolean {
    return enabled && text.trim() === "";
}
