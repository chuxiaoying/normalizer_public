class StaticProduct<T> {
    static int revisions;
    static {
        revisions = 5;
        if (revisions == 5) throw new IllegalStateException();
    }
    final T value;
    StaticProduct(T value) { this.value = value; }
}
class TicketCode {
    static int readValid(int value) { return value; }
}
