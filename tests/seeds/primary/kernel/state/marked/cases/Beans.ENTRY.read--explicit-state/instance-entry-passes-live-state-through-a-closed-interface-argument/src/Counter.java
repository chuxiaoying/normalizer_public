import normalizer.intrinsics.N;

interface Rate {
    int apply(int amount);
}

final class LocalRate implements Rate {
    public int apply(int amount) {
        return amount + 4;
    }
}

class Counter {
    @N.EntryState
    int adjustment;

    int read(int value) {
        return applyRate(new LocalRate(), value + adjustment);
    }

    int applyRate(Rate rate, int amount) {
        return rate.apply(amount);
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
