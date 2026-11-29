class AliasCollection {
    static int total(int[] values, int index, int next) {
        int[] alias = values;
        if (index == 1) return next;
        alias[1] = next;
        return values[index];
    }
}
