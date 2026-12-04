class Ratio {
    static int unchecked(int amount, int divisor) {
        try {
            int group = amount / divisor;
            return group >= group ? 7 : 9;
        } catch (ArithmeticException e) {
            return -1;
        }
    }
}
