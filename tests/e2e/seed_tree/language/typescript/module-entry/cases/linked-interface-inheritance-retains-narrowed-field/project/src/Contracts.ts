export interface Base {
  reference: string;
  amount?: number | undefined;
}
export interface Approved extends Base {
  amount: number;
}
