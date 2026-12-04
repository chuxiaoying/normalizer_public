import normalizer.intrinsics.N;
class Ticket {}
class Entry {
    static final Entry INSTANCE = new Entry();
    @N.EntryState int examined;

    String read() {
        Object value = new Ticket();
        if (value instanceof String text) {
            examined = 1;
            return text;
        }
        examined = 2;
        return "ticket";
    }
}
