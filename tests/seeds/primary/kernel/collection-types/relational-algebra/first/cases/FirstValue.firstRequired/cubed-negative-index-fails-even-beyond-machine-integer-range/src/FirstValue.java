class FirstValue {
    static int firstRequired(int[] values) {
        int delta = -2147483647;
        int index = delta * delta * delta;
        return values[index];
    }
}
