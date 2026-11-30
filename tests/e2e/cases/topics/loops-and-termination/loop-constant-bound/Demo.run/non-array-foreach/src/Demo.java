class Demo {
    static int run(int n) {
        int total = 0;
        for (int v : n) {
            total = total + v;
        }
        return total;
    }
}
