final class Box<T> {
    final T label;
    Box(T label) { this.label = label; }
}
class TicketCode {
    static String readValid(String label) {
        return new Box<String, String>(label).label;
    }
}
