class AliasCollection {
    static int total(int[] values, int index) {
        int old = values[1];
        values[1] = old;
        return values[index];
    }
}
