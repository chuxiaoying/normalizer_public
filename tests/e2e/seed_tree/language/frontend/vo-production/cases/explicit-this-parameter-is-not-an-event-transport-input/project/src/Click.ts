function read(this:void):number{return 8;}
/** @N entryState */
const counter={count:0};
export function onClick():void{
counter.count=read();
}
