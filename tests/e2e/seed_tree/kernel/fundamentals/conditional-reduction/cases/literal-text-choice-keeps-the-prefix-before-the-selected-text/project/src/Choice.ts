export function label(priority: boolean): string {
    return "bill:" + (priority ? "FAST" : "NORMAL");
}
