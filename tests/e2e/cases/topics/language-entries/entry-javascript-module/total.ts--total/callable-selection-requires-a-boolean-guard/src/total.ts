function choose(n:number):(()=>number)|null{return n?()=>9:null;} export function total(n:number):number{return choose(n)?.()??0;}
