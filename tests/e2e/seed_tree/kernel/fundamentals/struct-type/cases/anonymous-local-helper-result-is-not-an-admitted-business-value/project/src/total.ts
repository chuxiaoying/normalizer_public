function pack(n:number):{value:number}{return {value:n};} export function total(n:number):number{const p=pack(n + 1);return n === 0 ? n : p.value;}
