import normalizer.intrinsics.N;
class ClockRead {
    static long run(boolean change, long before) {
        long value = before;
        while (change) { value = N.currentTimeMillis(); break; }
        return value;
    }
}
