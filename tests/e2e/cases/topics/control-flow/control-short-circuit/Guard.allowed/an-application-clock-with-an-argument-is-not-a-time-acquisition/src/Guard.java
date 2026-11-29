import normalizer.intrinsics.N;

class LocalClock {
    long currentTimeMillis(int hour) { return hour * 60L; }
}

class Guard {
    static final LocalClock N = new LocalClock();

    static boolean allowed(int amount) {
        return N.currentTimeMillis(amount) > 120;
    }
}
