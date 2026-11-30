class Demo {
    static int run(int n) {
        int total = 0;
        int i = 0;
        while (i < n) {
            total = 1 + (i < 2 ? 1 : 2);
            i = i + 1;
        }
        return 0;
    }
}
