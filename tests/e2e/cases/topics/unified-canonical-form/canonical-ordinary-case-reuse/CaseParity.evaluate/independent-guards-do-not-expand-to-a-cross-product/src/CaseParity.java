class CaseParity {
    static int evaluate(boolean enabled, int a, int b, int shift, boolean include) {
        int left = enabled ? 2 : 5;
        int right = include ? 3 : 7;
        return left + right;
    }
}
