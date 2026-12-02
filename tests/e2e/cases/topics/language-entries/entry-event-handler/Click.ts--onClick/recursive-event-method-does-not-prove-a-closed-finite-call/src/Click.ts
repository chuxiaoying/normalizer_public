function step(n:number):number{return step(n);}
/** @N entryState */
const counter={count:0};
export function onClick():void{
counter.count = step(2);
}
