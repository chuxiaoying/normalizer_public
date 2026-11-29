class Ratio {
    static int unchecked(int a, int b, int d) {
        if (d == 0) return 0;
        return (d * (b * a)) / d;
    }
}
