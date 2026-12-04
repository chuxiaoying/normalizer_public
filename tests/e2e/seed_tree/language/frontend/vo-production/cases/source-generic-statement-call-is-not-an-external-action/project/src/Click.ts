function use<T>(n:T):void{}
/** @N entryState */
const counter={count:0};
export function onClick():void{
use<number>(4); counter.count=8;
}
