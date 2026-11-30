import normalizer.intrinsics.N;
class Rejected extends RuntimeException {}
class ClockRead {
    static long run(boolean reject) {
        long earlier = N.currentTimeMillis();
        if (reject) throw new Rejected();
        long later = N.currentTimeMillis();
        return later - later;
    }
}
