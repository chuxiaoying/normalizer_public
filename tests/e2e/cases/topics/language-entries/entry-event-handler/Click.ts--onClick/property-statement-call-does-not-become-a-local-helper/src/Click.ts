/** @N entryState */
const counter={count:0};
export function onClick(input:{use:()=>void}):void{
input.use();counter.count=8;
}
