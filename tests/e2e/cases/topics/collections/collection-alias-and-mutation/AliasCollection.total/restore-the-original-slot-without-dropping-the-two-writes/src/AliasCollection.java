class AliasCollection {
    static int total(int[] values, int replacement) {
        int[] alias = values;
        int previous = alias[0];
        values[0] = replacement;
        alias[0] = previous;
        int total = 0;
        for (int value : alias) total += value;
        return total;
    }
}
