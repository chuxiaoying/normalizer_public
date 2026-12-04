interface Service {read():Promise<number>;}
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{
let task=service.read(); const n=await task;
}
