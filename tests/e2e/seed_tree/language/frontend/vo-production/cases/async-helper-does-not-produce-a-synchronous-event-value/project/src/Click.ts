async function advance(value:number):Promise<number>{return value+1;}
/** @N entryState */
const counter={count:0};
export function onClick():void{
const pending=advance(8); counter.count=3;
}
