interface Service {
/** @param units business quantity */
read(units:number):Promise<number>; }
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{
    await service.read(1);
}
