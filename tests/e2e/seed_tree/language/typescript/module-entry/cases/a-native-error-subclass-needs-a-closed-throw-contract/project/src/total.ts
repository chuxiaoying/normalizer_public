class LocalFailure { reason="stop"; } export function total(amount:number):number{ if(amount>0) throw new LocalFailure(); return amount; }
