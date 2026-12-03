class Capacity {
    static int checkedLength(int length, int index, int value) {
        if (length <= 0 || index < 0 || index >= length) return 0;
        int[] updated = new int[length];
        int[] untouched = new int[length];
        updated[index] = value;
        return untouched[index];
    }
}
