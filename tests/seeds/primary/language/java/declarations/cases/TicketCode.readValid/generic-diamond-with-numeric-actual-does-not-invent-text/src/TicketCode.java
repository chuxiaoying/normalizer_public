class Crate<T> { final T item; Crate(T item) { this.item = item; } }
class TicketCode { static int readValid(int value) { var crate = new Crate<>(value); return value; } }
