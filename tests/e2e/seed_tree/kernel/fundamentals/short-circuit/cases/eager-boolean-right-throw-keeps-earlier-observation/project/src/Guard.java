import normalizer.intrinsics.N;

class Guard {
    static boolean allowed(int cut) {
        return (N.currentTimeMillis() > cut) ^ fail();
    }

    static boolean fail() { throw new IllegalArgumentException("right"); }
}
