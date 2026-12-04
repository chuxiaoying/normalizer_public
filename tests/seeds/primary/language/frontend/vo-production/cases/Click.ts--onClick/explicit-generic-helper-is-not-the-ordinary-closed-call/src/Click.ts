function combine<T>(value:number):number{return value;}
/** @N entryState */
const counter={count:0};
export function onClick():void{
counter.count = combine<number>(4);
}
