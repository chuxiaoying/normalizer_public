class CanonicalArray {
    static int digits(boolean hasSecondary) {
        int[] filled = {7, 12};
        int[] single = {5};
        try {
            return (hasSecondary ? filled : single)[1];
        } catch (ArrayIndexOutOfBoundsException noSecondary) {
            return 4;
        }
    }
}
