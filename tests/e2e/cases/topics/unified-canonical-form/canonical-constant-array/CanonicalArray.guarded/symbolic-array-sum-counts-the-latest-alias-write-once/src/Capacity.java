class Capacity {
    static int checkedLength(int length, int first, int second, int value) {
        if (length <= 0 || first < 0 || first >= length || second < 0 || second >= length) return value;
        if (first != second) return value;
        int[] slots = new int[length];
        int[] alias = slots;
        slots[first] = 7;
        alias[second] = value;
        int total = 0;
        for (int slot : slots) total += slot;
        return total;
    }
}
