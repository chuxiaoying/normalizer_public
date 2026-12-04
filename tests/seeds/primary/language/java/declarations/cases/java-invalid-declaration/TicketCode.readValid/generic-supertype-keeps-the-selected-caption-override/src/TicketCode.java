class Caption<T> {
    private final T label;

    Caption(T label) { this.label = label; }

    T display() { return label; }
}

final class PriorityCaption extends Caption<String> {
    PriorityCaption(String label) { super(label); }

    @Override String display() { return "Priority: " + super.display(); }
}

class TicketCode {
    static String readValid(boolean priority) {
        Caption<String> caption = priority
            ? new PriorityCaption("order")
            : new Caption<String>("order");
        return caption.display();
    }
}
