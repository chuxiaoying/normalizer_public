export const controller = {
  base: 7,
  read(value: number): number { /* @normalizer-ir value = count from [0, 1) */ return this.base + value; }
} as const;
