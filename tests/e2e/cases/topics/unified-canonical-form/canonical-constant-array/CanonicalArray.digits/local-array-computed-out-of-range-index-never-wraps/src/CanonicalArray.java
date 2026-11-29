class CanonicalArray {
    static int digits(int next) {
        int[] values = {2, 7};
        int index = 2147483647;
        index += 1;
        try {
            values[index] = next;
        } catch (ArrayIndexOutOfBoundsException failure) {
            return values[0];
        }
        return 0;
    }
}
