class Capacity {
    static int checkedLength(int length, int index, int value) {
        if (length <= 1 || index <= 0 || index >= length) return 0;
        int[] values = new int[length];
        values[index] = value;
        return values[0];
    }
}
