class CaseParity {
    static int evaluate(boolean enabled, int a, int b, int shift, boolean include) {
        int left = enabled ? 7 : 23;
        int right = enabled ? 2 : 8;
        return left - right;
    }
}
