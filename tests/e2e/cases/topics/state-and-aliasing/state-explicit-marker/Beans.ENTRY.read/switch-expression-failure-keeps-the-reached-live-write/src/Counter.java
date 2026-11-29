import normalizer.intrinsics.N;

class Counter {
    @N.EntryState
    int value;

    int read(int mode) {
        return switch (mode) {
            case 0 -> {
                value += 2;
                throw new IllegalArgumentException("closed");
            }
            default -> value;
        };
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
