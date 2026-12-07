interface Quote { units?: number }
interface Box { quote: Quote }
export function run(data: Box): number {
    const units = data.quote.units;
    if (units === undefined) return 5;
    return units;
}
