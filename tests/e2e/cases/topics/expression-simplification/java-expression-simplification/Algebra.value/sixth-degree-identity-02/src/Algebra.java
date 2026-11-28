class Algebra {
    static int value(int w, int x) {
        return (w + x) * (w - x) * ((w + x) * (w - x)) * ((w + x) * (w - x)) - (w * w - x * x) * (w * w - x * x) * (w * w - x * x);
    }
}
