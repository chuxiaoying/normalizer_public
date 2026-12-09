type Box<T> = { item: T };
type Ticket = { code: string };
type Batch<T, U> = { total: number; ready: U };

export function quote(textBox: Box<string>, boolBox: Box<boolean>, batch: Batch<Box<Ticket>, boolean>): string {
    return textBox.item;
}
