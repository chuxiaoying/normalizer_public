class Stop extends RuntimeException {}
class AssignmentConversion {
    static int settle(boolean failed, int value) {
        if (failed) throw new Stop();
        return value;
    }
    static int read(boolean failed, int previous, int replacement) {
        int current = previous;
        try { return (current = settle(failed, replacement)); }
        catch (Stop ignored) { return current; }
    }
}
