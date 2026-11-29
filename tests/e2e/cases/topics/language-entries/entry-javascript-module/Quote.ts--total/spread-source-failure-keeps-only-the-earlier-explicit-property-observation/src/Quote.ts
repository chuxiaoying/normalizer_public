import * as N from "@normalizer/stdlib";

function getAmount(): number {
  throw new TypeError("missing quote patch");
}

export function total(): number {
  const quote = {
    before: N.currentTimeMillis(),
    ...{ amount: getAmount() },
    after: N.currentTimeMillis(),
  };
  return quote.amount + quote.before + quote.after;
}
