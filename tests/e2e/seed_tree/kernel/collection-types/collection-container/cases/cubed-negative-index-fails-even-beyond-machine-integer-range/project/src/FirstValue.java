class FirstValue {
    static int firstRequired(int[] values) {
        int delta = -4194304;
        int index = delta * delta * delta;
        return values[index];
    }
}
