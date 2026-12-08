class Capacity {
    static int checkedLength(int requested) {
        int total = 0;
        for (int slot : new int[requested]) total += slot + 2;
        return total;
    }
}
