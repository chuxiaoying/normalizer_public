interface Root { amount: number }
interface Left extends Root { rebate: number }
interface Right extends Root { tax: number }
interface Invoice extends Left, Right {}

export function run(x: Invoice, flag: boolean): number {
    return flag ? x.amount + x.tax : x.amount - x.rebate;
}
