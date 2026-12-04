final class Caption<T> {
    final T text;
    Caption(T text) { this.text = text; }
}

class TicketCode {
    static String readValid(boolean changed, String before, String after) {
        var slot = new Caption<>(before);
        var saved = slot;
        slot = new Caption<>(after);
        return changed ? slot.text : saved.text;
    }
}
