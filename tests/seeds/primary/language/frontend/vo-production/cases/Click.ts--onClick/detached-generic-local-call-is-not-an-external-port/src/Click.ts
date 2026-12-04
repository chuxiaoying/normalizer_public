function local<T>(value:T):void{}
async function launch():Promise<void>{await local<number>(2);}
/** @N entryState */
const counter={count:0};
export function onClick():void{void launch();counter.count=4;}
