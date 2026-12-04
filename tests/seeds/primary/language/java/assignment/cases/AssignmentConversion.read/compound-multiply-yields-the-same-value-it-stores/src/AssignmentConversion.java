class AssignmentConversion {
    static int read(int before, int factor) {
        int current = before;
        return (current *= factor) - current;
    }
}
