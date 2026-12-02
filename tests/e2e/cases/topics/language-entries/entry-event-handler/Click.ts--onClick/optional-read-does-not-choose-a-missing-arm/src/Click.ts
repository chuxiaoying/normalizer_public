/** @N entryState */
const counter={count:0,ready:false,label:""};
export function onClick(input: {units:number} | null):void{
counter.count = input?.units ?? 0;
}
