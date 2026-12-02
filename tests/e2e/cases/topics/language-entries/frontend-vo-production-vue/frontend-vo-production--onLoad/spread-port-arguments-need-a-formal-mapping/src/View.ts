interface Service {read(n:number):Promise<number>;}
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{
const n=await service.read(...([2] as const));
}
