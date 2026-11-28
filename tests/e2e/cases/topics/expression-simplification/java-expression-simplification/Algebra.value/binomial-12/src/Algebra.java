class Algebra {
    static int value(int x, int y) {
        return (x + y) * (x + y) * (x + y) * (x + y) * (x + y) * (x + y) * (x + y) * (x + y) * (x + y) * (x + y) * (x + y) * (x + y)
                - (1 * y * y * y * y * y * y * y * y * y * y * y * y
                    + 12 * x * y * y * y * y * y * y * y * y * y * y * y
                    + 66 * x * x * y * y * y * y * y * y * y * y * y * y
                    + 220 * x * x * x * y * y * y * y * y * y * y * y * y
                    + 495 * x * x * x * x * y * y * y * y * y * y * y * y
                    + 792 * x * x * x * x * x * y * y * y * y * y * y * y
                    + 924 * x * x * x * x * x * x * y * y * y * y * y * y
                    + 792 * x * x * x * x * x * x * x * y * y * y * y * y
                    + 495 * x * x * x * x * x * x * x * x * y * y * y * y
                    + 220 * x * x * x * x * x * x * x * x * x * y * y * y
                    + 66 * x * x * x * x * x * x * x * x * x * x * y * y
                    + 12 * x * x * x * x * x * x * x * x * x * x * x * y
                    + 1 * x * x * x * x * x * x * x * x * x * x * x * x);
    }
}
