class Demo {
    static final Demo INSTANCE = new Demo();

    int run(int x) {
        int y = x;
        y.v = 1;
        return y;
    }
}
