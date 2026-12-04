class Caption<T> {
    final T text;

    Caption(T text) { this.text = text; }
}

class TicketCode {
    static String readValid(int value) {
        Caption<String> caption = new Caption<String>("old");
        Caption<String> old = caption;
        caption = new Caption<java.lang.String>("new");
        return old.text + ":" + caption.text;
    }
}
