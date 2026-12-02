interface Item { units:number } interface Bundle { left:Item; right:Item } export function total(bundle:Bundle):number {return bundle.left.units;}
