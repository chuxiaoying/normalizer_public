/** @N entryState */
const counter={count:0};
export function* onLoad():Generator<number>{counter.count=3;yield 2;}
