type Historic = { readonly memo: string | null };
type Current = { readonly memo: string };
type Quote = { readonly previous: Historic; readonly current: Current };

export function total(quote: Quote): string {
    return quote.previous.memo ?? quote.current.memo;
}
