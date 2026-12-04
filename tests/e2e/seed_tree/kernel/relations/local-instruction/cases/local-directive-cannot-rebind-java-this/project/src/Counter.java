class Counter {
    int read(int value) {
        /* @normalizer-ir this = count from [0, 1) */
        return value;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
