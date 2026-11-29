export function eligible(p: boolean, q: boolean, r: boolean, g: boolean): boolean {
    return (p
               ? (q
                     ? (r ? (g ? true : true) : (g ? true : false))
                     : (r ? (g ? true : true) : (g ? true : false)))
               : (q
                     ? (r ? (g ? true : true) : (g ? true : false))
                     : (r ? (g ? false : false) : (g ? false : false))));
}
