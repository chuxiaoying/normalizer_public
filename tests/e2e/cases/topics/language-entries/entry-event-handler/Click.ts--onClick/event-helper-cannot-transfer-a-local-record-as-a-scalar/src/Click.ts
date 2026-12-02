type Row={units:number};
function use(record:Row):void{}
/** @N entryState */
const counter={count:0};
export function onClick():void{
const record={units:5}; use(record); counter.count=4;
}
