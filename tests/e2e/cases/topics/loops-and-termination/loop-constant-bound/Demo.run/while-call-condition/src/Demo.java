class Demo {
    static int f(int x) { return x; }

    static int run(int n) {
        int x = 0;
        while (f(x) > 0) {
            x = x + 1;
        }
        return x;
    }
}
