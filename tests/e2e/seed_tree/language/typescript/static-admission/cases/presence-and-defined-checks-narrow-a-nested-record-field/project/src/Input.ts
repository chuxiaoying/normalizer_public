interface Quote { units?: number }
interface Box { quote: Quote }
export function run(data: Box): number {
    if (!("units" in data.quote)) return 3;
    if (data.quote.units === undefined) return 5;
    return data.quote["units"];
}
