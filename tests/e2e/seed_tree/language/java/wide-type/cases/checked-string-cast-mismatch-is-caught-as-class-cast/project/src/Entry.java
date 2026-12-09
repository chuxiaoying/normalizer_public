class Ticket {}

class Entry {
    static String read() {
        Object wide = new Ticket();
        try {
            return (String) wide;
        } catch (ClassCastException failure) {
            return "mismatch";
        }
    }
}
