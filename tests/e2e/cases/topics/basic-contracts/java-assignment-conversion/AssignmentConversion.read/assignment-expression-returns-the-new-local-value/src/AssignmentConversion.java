class AssignmentConversion {
    static int read(int before, int after) {
        int current = before;
        return (current = after) + current;
    }
}
