class GuardedResult {
    static int pure(boolean rush, int a, int b, int c, int d) {
        return (rush ? a : b) * (c * d * a * b * c * d * a * b * c * d);
    }
}
