class Algebra {
    static int value(int w, int x, int y, int z) {
        return (y * y + z * z) * (w * w + x * x) - (y * w - z * x) * (y * w - z * x) - (y * x + z * w) * (y * x + z * w);
    }
}
