class AssignmentConversion {
    static int difference(int earlier, int later) { return earlier - later; }
    static int read(int before, int after) {
        int current = before;
        return difference((current = after), current);
    }
}
