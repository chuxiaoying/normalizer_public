class AssignmentConversion {
    static int read(int before, int divisor) {
        int current = before;
        try { return (current /= divisor); }
        catch (ArithmeticException ignored) { return current; }
    }
}
