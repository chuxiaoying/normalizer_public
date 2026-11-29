class Bound {
    static boolean safe(double x, double y) {
        return x * y >= 0.625 || y * x <= 0.625;
    }
}
