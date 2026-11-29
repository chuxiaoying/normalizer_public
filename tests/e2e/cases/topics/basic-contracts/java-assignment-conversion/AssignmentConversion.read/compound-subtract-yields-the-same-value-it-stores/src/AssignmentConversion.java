class AssignmentConversion {
    static int read(int before, int next) {
        int current = before;
        return (current -= next) - current;
    }
}
