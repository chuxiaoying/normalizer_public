function read<T>(value:T):number{return 4;}
/** @N entryState */
const counter={count:0};
export function onClick():void{
counter.count = read(4);
}
