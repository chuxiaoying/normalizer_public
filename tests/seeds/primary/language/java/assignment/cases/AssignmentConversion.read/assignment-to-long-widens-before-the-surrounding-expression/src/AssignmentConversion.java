class AssignmentConversion {
    static long read(int before, int replacement) {
        long current = before;
        return (current = replacement) + 2L;
    }
}
