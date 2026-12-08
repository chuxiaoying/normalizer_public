interface OpenTotals { [name: string]: number }
interface Quote extends OpenTotals { total: number }

export function run(quote: Quote): number {
    return quote.total;
}
