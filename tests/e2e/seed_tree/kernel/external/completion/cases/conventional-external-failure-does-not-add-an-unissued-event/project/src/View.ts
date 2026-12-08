interface Service {
/** @N rejects ExternalFailure */
read():Promise<number>; }
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{
    if (false) await service.read();
}
