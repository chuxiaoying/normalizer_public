async function read():Promise<number>{return 3;}
export async function onLoad():Promise<void>{
const n = await read();
}
