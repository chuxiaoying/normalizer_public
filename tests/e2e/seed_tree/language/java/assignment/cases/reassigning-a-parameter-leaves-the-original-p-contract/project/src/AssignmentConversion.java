class AssignmentConversion {
    static int read(int previous, int replacement) {
        return (previous = replacement) == previous ? previous : 0;
    }
}
