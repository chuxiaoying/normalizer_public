class GuardedResult {
    static int pure(boolean rush, int a, int b, int c, int d) {
        return (!rush ? b : a) * (c * d * a * b * c * d * a * b * c * c * d);
    }
}
