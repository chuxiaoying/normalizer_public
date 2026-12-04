function label(available: boolean): unknown {
    if (available) return "false";
    throw new Error("label missing");
}

export function total(available: boolean): string {
    switch (false) {
      case label(available): return "matched";
      default: return "default";
    }
}
