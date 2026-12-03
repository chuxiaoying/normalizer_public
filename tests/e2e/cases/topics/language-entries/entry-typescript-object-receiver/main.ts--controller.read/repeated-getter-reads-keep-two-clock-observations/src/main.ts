import * as N from '@normalizer/stdlib';

export const controller = {
  get tick(): number { return N.currentTimeMillis(); },
  read(): number { return this.tick - this.tick; },
} as const;
