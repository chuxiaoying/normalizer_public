class Token { units = 0; }
interface Box { units: number }
function isToken(box: Box): boolean { return box instanceof Token; }
export function total(useToken: boolean): boolean {
  return isToken(useToken ? new Token() : { units: 0 });
}
