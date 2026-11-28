class Algebra {
    static int value(int w, int x, int y, int z) {
        return (y * y + x * x) * (z * z + w * w) - (y * z - x * w) * (y * z - x * w) - (y * w + x * z) * (y * w + x * z);
    }
}
