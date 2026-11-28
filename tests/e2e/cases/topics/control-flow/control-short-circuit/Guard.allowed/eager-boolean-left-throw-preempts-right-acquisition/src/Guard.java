import normalizer.intrinsics.N;

class Guard {
    static boolean allowed() {
        return fail() & (N.currentTimeMillis() > 0);
    }

    static boolean fail() { throw new IllegalArgumentException("left"); }
}
