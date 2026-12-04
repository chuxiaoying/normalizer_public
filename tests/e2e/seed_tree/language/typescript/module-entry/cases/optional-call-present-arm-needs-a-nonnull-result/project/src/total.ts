function choose(flag:boolean):(()=>number|null)|null{return flag?()=>null:null;} export function total(flag:boolean):number{return choose(flag)?.()??9;}
