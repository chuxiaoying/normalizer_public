function fixed():number{return 7;} export const values={units:1} as const; export const controller={count:values.units,read(x:number):number{return x + this.count;}} as const;
