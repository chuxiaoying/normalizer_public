import * as N from "@normalizer/stdlib";
/** @N entryState */
const counter={count:0,ready:false,label:""};
export function onClick(note:string):void{
counter.label=N.trim(note);
}
