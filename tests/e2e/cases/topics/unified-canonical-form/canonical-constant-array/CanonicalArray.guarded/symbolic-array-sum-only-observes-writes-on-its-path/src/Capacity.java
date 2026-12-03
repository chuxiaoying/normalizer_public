class Capacity {
    static int checkedLength(boolean useWrite, int length, int index, int value) {
        if (length <= 0 || index < 0 || index >= length) return 0;
        int[] slots = new int[length];
        if (useWrite) slots[index] = value;
        if (useWrite) return 0;
        int total = 0;
        for (int item : slots) total += item;
        return total;
    }
}
