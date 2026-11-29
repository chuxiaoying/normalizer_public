class AliasCollection {
    static int total(int[] values, int next, boolean enabled, boolean override) {
        int[] alias = values;
        if (values.length > 1) {
            if (enabled) values[1] = next;
            if (override) alias[1] = next + 1;
        }
        int sum = 0;
        for (int value : values) sum += value;
        return sum;
    }
}
