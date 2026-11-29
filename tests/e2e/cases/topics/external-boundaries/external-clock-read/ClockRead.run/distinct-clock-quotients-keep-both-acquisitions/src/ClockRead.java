import normalizer.intrinsics.N;

class ClockRead {
    static boolean run() {
        long first = N.currentTimeMillis() / 5;
        long second = N.currentTimeMillis() / 5;
        return first >= second;
    }
}
