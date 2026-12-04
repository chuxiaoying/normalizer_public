function loop(n:number):number{return n===0?1:loop(n-1);} export function total(n:number):number{return loop(n);}
