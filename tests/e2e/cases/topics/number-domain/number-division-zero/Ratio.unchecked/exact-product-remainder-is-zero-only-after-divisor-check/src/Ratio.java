class Ratio {
    static int unchecked(int a, int b, int d) {
        return ((a * d) * b) % d;
    }
}
