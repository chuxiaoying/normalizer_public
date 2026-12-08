async function local(n:number):Promise<number>{return 2*n;} export async function total(n:number):Promise<number>{const x=await local(n);return x;}
