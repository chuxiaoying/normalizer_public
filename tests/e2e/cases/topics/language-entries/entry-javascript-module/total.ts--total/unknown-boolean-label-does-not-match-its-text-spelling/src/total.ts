function label(): unknown {
    return true;
}

export function total(): string {
    switch ("true") {
      case label(): return "matched";
      default: return "default";
    }
}
