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
        int[] data = {9};
        try {
            data[choose(3)] += amount();
        } catch (ArrayIndexOutOfBoundsException failure) {
            return data[0];
        }
        return 0;
    }
}
