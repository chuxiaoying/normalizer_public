class ZeroTrip {
    static int run(int x) {
        for (int i = 0; i < 0; i++) {
            x += i + 1;
        }
        return x;
    }
}
