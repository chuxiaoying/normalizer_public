class CanonicalArray {
    static int digits(int index, int next) {
        int[] values = {2, 7};
        int[] alias = values;
        try {
            values[index] = next;
        } catch (ArrayIndexOutOfBoundsException failure) {
            return alias[0];
        }
        return alias[0];
    }
}
