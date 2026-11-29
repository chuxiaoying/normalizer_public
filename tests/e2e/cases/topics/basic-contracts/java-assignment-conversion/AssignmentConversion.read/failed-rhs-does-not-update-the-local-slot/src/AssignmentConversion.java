class Stop extends RuntimeException {}
class AssignmentConversion {
    static int stop() { throw new Stop(); }
    static int read(int before) {
        int current = before;
        try { return 1 + (current = stop()); }
        catch (Stop ignored) { return current; }
    }
}
