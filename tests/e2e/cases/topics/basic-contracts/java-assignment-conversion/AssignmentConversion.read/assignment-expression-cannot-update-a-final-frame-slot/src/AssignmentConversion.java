class AssignmentConversion {
    static int read(int before, int after) {
        final int current = before;
        return (current = after);
    }
}
