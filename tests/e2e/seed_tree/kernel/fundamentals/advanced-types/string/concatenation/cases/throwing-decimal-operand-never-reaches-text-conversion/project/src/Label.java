class Label {
    static double read() { throw new IllegalArgumentException("no amount"); }
    static String make() { return read() + " kg"; }
}
