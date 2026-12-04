interface Box{n:number} function choose():((box:Box)=>number)|null{return box=>box.n;} export function total(x:number):number{return choose()?.({n:x})??0;}
