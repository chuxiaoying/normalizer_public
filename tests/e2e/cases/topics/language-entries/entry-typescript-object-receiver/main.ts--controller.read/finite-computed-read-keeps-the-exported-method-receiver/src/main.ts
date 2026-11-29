export const controller = {
  base: 7,
  read(preferred: boolean, extra: number): number {
    const values = { standard: this.base, preferred: this.base + extra };
    const key = preferred ? "preferred" : "standard";
    return values[key];
  },
} as const;
