class Box<T> {
    final T item;
    Box(T item) { this.item = item; }
}

class TicketCode {
    static int tag(String value) { return 1; }
    static int tag(Object value) { return 2; }

    static int readValid(String value) {
        Box<String> text = new Box<String>(value);
        Box<Object> object = new Box<Object>(value);
        return 10 * tag(text.item) + tag(object.item);
    }
}
