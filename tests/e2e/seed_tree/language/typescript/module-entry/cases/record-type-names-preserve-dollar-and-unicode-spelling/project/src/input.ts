interface $Invoice { amount: number }
interface 发票 { 金额: number }

export function run(dollar: $Invoice, chinese: 发票): number {
    return dollar.amount + chinese.金额;
}
