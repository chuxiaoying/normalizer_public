function choose():((value:number)=>number)|null{return <T>(value:number)=>value+2;} export function total(x:number):number{return choose()?.(x)??0;}
