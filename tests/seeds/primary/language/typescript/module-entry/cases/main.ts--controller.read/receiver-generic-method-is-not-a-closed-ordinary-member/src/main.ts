export const controller = {
  base: 7,
  read<T>(value: number): number { return this.base + value; }
} as const;
