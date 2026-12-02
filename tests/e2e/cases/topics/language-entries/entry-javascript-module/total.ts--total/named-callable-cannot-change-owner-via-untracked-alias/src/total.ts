export function total(source:{read:()=>number}):number { const alias=source; return alias.read(); }
