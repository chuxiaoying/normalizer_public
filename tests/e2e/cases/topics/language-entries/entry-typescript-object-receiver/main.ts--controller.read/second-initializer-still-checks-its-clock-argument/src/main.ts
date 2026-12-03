import * as N from '@normalizer/stdlib';

function offset(amount: number): number {
  return amount + 1;
}

export const controller = {
  left: offset(2),
  right: offset(N.currentTimeMillis()),
  read(value: number): number { return this.left + this.right + value; },
} as const;
