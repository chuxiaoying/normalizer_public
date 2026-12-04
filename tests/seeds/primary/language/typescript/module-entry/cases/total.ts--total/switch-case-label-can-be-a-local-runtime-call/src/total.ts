function label(): number {
    return 2;
}
export function total(): string {
    switch (2) {
      case label(): return "matched";
      default: return "default";
    }
}
