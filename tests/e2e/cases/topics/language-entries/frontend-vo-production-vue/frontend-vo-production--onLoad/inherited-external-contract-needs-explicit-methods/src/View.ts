interface Base {read():Promise<number>;}
interface Service extends Base {}
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{

}
