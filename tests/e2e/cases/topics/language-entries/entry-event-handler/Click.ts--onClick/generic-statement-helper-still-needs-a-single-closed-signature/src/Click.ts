function use<T>(value:T):void{}
/** @N entryState */
const counter={count:0};
export function onClick():void{
use(2);counter.count=4;
}
