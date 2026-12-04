class CaseParity {
    static int evaluate(boolean enabled, int a, int b, int shift, boolean include) {
        int left = enabled ? 3 : 5;
        int right = !enabled ? 7 : 4;
        return left * right;
    }
}
