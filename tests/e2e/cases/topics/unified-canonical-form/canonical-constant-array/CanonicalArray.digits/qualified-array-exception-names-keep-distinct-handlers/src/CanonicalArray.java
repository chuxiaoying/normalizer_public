class CanonicalArray {
    static int digits(boolean negative) {
        try {
            if (negative) return new int[-1].length;
            int[] empty = {};
            return empty[0];
        } catch (java.lang.NegativeArraySizeException size) {
            return 3;
        } catch (java.lang.ArrayIndexOutOfBoundsException bounds) {
            return 5;
        }
    }
}
