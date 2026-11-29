class AssignmentConversion {
    static int read(int before, int after) {
        int first = before;
        int second = before;
        return (first = second = after) + first + second;
    }
}
