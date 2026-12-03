class AssignmentConversion {
    static int read() {
        long value = 0L;
        int assigned = (int) (value = 4294967297L);
        int compounded = (int) (value += 2L);
        int previous = (int) value++;
        int next = (int) ++value;
        return assigned * 10000 + compounded * 1000 + previous * 100 + next * 10 + (int) value;
    }
}
