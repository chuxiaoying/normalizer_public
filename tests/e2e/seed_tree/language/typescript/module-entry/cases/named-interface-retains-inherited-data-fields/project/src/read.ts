interface AccountBase { amount: number }
interface Account extends AccountBase { enabled: boolean }
export function amount(input: Account): number {
  return input.amount;
}
