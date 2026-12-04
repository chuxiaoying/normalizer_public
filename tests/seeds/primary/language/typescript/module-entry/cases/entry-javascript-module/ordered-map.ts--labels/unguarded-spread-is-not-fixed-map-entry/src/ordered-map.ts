export function labels(label:string):ReadonlyMap<string,string> { const rows: [string,string][]=[["x",label]]; return new Map([...rows]); }
