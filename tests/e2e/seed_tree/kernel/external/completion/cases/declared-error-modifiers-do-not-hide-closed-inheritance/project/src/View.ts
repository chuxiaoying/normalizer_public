export class SourceError extends Error {}
interface Service {
/** @N rejects SourceError */
read():Promise<number>; }
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{
    await service.read();
}
