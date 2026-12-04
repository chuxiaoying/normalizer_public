import normalizer.intrinsics.N;
class ClockRead {
    static int run(boolean mode, boolean detailed, boolean fast, int value) {
        boolean gate = mode ? N.currentTimeMillis() > value : (detailed && fast);
        if (gate && detailed) return 10;
        if (!gate || !detailed) return 20;
        return 30;
    }
}
