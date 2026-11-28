import normalizer.intrinsics.N;

class ClockRead {
    @N.EntryState int count;

    int run(boolean fail) {
        return second(first(fail), twice(update()));
    }

    int first(boolean fail) {
        this.count = 1;
        if (fail) throw new IllegalArgumentException();
        return 0;
    }

    int update() {
        this.count = 2;
        long observed = N.currentTimeMillis();
        return this.count;
    }

    int twice(int value) {
        return value + value;
    }

    int second(int ignored, int used) {
        return used;
    }
}

class Beans {
    static final ClockRead ENTRY = new ClockRead();
}
