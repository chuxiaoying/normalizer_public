function helper():number{return 1;}
/** @N entryState */
const counter={count:0,ready:false,label:""};
export function onClick():void{
const unused=helper; counter.count=5;
}
