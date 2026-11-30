class Counter {
    int unused;

    int read() {
        int count;
        /* @normalizer-ir count = count from [12, 14) */
        return count;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
