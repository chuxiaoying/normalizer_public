class Crate<T> {
    final T item;
    Crate(T item) { this.item = item; }
}

class TicketCode {
    static int rate(String item) { return 9; }
    static int rate(Object item) { return 2; }

    static int readValid(int value) {
        var crate = new Crate<>(null);
        return value + rate(crate.item);
    }
}
