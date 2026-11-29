import normalizer.intrinsics.N;

class Counter {
    @N.EntryState
    int value;

    int read(int mode) {
        switch (mode) {
            case 1:
                try {
                    return value;
                } finally {
                    value += 2;
                }
            default:
                return value;
        }
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
