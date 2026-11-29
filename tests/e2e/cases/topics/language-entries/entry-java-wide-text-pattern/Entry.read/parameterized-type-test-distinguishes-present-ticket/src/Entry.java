final class Ticket<T> {
    final T reference;
    Ticket(T reference) { this.reference = reference; }
}
class Entry {
    static int read(boolean available) {
        Ticket<String> ticket = available ? new Ticket<String>("issued") : null;
        return ticket instanceof Ticket<String> ? 1 : 0;
    }
}
