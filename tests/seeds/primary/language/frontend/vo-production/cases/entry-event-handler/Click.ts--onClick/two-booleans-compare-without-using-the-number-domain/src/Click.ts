/** @N entryState */
const counter={count:0,ready:false,label:""};
export function onClick(a:boolean,b:boolean):void{
counter.ready=a!==b;
}
