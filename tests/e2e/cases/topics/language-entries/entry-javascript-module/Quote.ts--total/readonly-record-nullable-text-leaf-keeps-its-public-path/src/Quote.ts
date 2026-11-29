type Memo = null | string;
type Line = { readonly memo: Memo };
type Quote = { readonly line: Line };
export function total(quote: Quote): string {
  return quote.line.memo ?? "fallback";
}
