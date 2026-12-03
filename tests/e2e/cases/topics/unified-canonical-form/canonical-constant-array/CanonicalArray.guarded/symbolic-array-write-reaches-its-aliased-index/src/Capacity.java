class Capacity {
    static int checkedLength(int length, int index, int value) {
        if (length <= 0 || index < 0 || index >= length) return value;
        int[] values = new int[length];
        int[] alias = values;
        alias[index] = value;
        if (index == 0) return values[0];
        return values[index];
    }
}
