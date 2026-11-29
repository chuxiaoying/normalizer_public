class AssignmentConversion {
    static int read(boolean priority) {
        int assigned;
        return (assigned = priority ? 7 : 2) * 10 + assigned;
    }
}
