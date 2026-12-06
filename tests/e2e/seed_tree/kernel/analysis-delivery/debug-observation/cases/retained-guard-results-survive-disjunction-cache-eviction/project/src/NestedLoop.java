class NestedLoop {
    static int count(int a, int b, int c, int d, int e, int f, int g, int h) {
        int result = 0;
        for (int i = 0; i < 12501; i++) {
            result = a > i ? 1 : 2;
            result = b > i ? 1 : 2;
            result = c > i ? 1 : 2;
            result = d > i ? 1 : 2;
            result = e > i ? 1 : 2;
            result = f > i ? 1 : 2;
            result = g > i ? 1 : 2;
            result = h > i ? 1 : 2;
        }
        return result;
    }
}
