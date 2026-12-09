record Known(int count) {}

class Entry {
    static boolean read() {
        Known current = new Known(4);
        Object seen = forward(current);
        Object other = forward(new Known(4));
        return current == seen && current != other && current != null && null != seen;
    }

    static Object forward(Object value) { return value; }
}
