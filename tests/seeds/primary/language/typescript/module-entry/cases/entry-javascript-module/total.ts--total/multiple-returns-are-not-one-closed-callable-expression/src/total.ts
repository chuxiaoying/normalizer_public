function choose(flag:boolean):(()=>number)|null{if(flag)return ()=>9;return null;} export function total(flag:boolean):number{return choose(flag)?.()??0;}
