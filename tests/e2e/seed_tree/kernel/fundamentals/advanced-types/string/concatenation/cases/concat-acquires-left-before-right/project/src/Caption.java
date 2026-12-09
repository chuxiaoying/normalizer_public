import normalizer.intrinsics.N;

class Caption {
    static String make() {
        return left() + right();
    }

    static String left() {
        long sample = N.currentTimeMillis();
        return sample == 0 ? "left-zero:" : "left-other:";
    }

    static String right() {
        long sample = N.currentTimeMillis();
        return sample == 1 ? "right-one" : "right-other";
    }
}
