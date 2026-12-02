export function total(flag:boolean):number{const parcel={choice:flag?{units:4}:{units:9,fee:1}};return parcel.choice.units;}
