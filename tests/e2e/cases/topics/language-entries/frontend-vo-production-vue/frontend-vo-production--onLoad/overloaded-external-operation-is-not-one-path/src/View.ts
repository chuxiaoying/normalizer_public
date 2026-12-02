interface Service { read(units:number):Promise<number>; read(label:string):Promise<number>; }
/** @N external */
declare const service: Service;
export async function onLoad():Promise<void>{

}
