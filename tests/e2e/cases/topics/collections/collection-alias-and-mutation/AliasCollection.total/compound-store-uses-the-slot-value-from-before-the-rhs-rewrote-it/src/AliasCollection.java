class AliasCollection {
    static int right(int[] values) { values[1] = 50; return 3; }
    static int total() {
        int[] values = {8, 20};
        values[1] += right(values);
        return values[1];
    }
}
