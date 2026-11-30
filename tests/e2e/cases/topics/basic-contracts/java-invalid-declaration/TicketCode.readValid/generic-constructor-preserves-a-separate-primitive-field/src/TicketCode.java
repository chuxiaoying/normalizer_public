class Label<T> {
    final T text;
    final int revision;

    Label(T text, int revision) {
        this.text = text;
        this.revision = revision;
    }
}

class TicketCode {
    static String readValid(int value) {
        Label<String> label = new Label<String>("invoice", 3);
        return label.revision == 3 ? label.text : "stale";
    }
}
