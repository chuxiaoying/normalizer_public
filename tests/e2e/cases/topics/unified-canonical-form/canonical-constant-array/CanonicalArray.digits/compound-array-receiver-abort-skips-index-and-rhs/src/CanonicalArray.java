import normalizer.intrinsics.N;

class CanonicalArray {
    static int choose(int slot) {
        long now = N.currentTimeMillis();
        return slot;
    }

    static int amount() {
        long now = N.currentTimeMillis();
        return 5;
    }

    static int digits() {
        try {
            (new int[-1])[choose(0)] += amount();
        } catch (NegativeArraySizeException failure) {
            return 9;
        }
        return 0;
    }
}
