interface Root { units: number }
interface Left extends Root { discount: number }
interface Right extends Root { surcharge: number }
interface Invoice extends Left, Right {}
export function price(invoice: Invoice): number {
  return invoice.units + invoice.surcharge - invoice.discount;
}
