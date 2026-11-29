class CanonicalArray {
    static int digits(boolean flag, int next) {
        int[] values = new int[1000001];
        int address = flag ? 5 : 1000000;
        values[address] = next;
        return values[5];
    }
}
