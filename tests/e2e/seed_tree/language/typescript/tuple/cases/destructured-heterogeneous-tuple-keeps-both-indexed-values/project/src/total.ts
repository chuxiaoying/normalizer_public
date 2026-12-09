export function total():number{const {items}={items:[3,"x"] as const};return items[1] === "x" ? items[0] : 0;}
