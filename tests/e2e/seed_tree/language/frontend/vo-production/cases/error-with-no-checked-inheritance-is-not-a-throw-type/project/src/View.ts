class Missing {}
interface Service { /** @N rejects Missing */
read():Promise<number>; }
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{

}
