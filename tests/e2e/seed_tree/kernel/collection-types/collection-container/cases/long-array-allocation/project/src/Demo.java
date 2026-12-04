class Demo {
    static final Demo INSTANCE = new Demo();

    int run(int x) {
        long[] values = new long[1];
        return x + (int) values[0];
    }
}
