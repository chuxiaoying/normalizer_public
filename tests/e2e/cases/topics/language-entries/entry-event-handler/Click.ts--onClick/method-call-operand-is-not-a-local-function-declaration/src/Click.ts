/** @N entryState */
const counter={count:0};
export function onClick(input:{read:()=>number}):void{
counter.count=input.read();
}
