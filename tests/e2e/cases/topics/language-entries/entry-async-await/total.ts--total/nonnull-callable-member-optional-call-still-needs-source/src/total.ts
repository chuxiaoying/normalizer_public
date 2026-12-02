export async function total(source:{read:()=>Promise<number>}):Promise<number>{const n=await source.read?.();return n;}
