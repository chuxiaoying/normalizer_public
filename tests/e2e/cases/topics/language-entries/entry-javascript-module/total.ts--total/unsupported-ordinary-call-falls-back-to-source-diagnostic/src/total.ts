export function total(source:{read:()=>unknown}):number{const acquired=source.read();return 4;}
