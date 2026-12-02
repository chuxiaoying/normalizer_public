type Reply = {ok:boolean};
type Receipt = [error: string | undefined, result?: Reply, ...trace: string[]];
function receipt(): Receipt { return [undefined, {ok:true}, "sent", "ack"]; }
export function traceCount(failed:boolean, detailed:boolean):number { const [error,result,...trace]=receipt(); return error === undefined && result?.ok ? trace.length : 0; }
