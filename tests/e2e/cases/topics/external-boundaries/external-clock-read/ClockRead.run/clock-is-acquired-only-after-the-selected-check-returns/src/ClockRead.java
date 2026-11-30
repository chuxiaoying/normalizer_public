import normalizer.intrinsics.N;

class Declined extends RuntimeException {}

class ClockRead {
    static int checked(boolean bad) {
        if (bad) throw new Declined();
        return 7;
    }

    static long run(boolean g0, boolean g1, boolean g2,
                    boolean b0, boolean b1, boolean b2, boolean b3) {
        return (g0 ? checked(b0) : g1 ? checked(b1)
            : g2 ? checked(b2) : checked(b3)) + N.currentTimeMillis();
    }
}
