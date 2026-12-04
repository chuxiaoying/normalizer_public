import normalizer.intrinsics.N;

final class Caption<T> {
    final T text;
    Caption(T text) { this.text = text; }
}

class TicketCode {
    @N.Nullable
    static String readValid() {
        Caption<String> emptyCaption = new Caption<>(null);
        return emptyCaption.text;
    }
}
