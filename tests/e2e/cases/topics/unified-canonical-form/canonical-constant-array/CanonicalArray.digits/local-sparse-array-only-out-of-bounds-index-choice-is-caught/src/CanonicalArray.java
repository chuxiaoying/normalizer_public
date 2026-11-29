class CanonicalArray {
    static int digits(boolean flag, int next) {
        int[] values = new int[1000001];
        int address = flag ? 1000001 : 1;
        try {
            values[address] = next;
        } catch (ArrayIndexOutOfBoundsException failure) {
            return values[1];
        }
        return values[1];
    }
}
