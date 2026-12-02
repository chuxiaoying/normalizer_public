async function inner(n:number):Promise<number>{return n+1;} export function total(n:number):number{const p=inner(n);return n;}
