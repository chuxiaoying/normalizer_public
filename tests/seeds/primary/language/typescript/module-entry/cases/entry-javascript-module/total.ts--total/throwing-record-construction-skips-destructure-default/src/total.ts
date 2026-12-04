function fail(): number { throw new TypeError("unavailable"); }
export function total(): number {
  const quote: { fee: number } = { fee: fail() };
  const { fee = 3 } = quote;
  return fee;
}
