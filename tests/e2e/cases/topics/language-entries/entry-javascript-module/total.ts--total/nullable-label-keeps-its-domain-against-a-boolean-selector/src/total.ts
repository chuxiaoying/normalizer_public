function label(hasText: boolean): unknown {
    if (hasText) return "false";
    return null;
}

export function total(hasText: boolean): string {
    switch (false) {
      case label(hasText): return "matched";
      default: return "default";
    }
}
