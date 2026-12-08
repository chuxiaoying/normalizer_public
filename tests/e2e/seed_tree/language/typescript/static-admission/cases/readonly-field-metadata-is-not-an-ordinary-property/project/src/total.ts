function initial(): number { throw new Error("unexpected initialization"); }
class Meta { readonly n = initial(); }
export function total(x: number): number { return x; }
