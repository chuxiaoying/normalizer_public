/** @N entryState */
const counter={count:0,ready:false,label:""};
type Input = { units: number };
export function onClick(input: Input | null):void{
counter.count = input?.units ?? 0;
}
