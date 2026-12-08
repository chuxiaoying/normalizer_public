class Entry {
    static int run(int value) {
        int[] values = {value, 20};
        int i = 0;
        values[i++]--;
        --values[i];
        return values[0] + 2 * values[1] + i;
    }
}
