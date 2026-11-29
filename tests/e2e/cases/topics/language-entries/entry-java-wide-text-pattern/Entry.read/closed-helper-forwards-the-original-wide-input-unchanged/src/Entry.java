class Entry {
    static Object read(Object value) { return forward(value); }
    private static Object forward(Object value) { return value; }
}
