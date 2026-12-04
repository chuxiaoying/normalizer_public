interface Routed {
    default String decorate(String label) { return "shipment/" + label; }
}
class Label<T> implements Routed {
    final T text;
    Label(T text) { this.text = text; }
}
class TicketCode {
    static String readValid(boolean priority) {
        Label<String> configured = new Label<String>(priority ? "express" : "regular");
        return configured.decorate(configured.text);
    }
}
