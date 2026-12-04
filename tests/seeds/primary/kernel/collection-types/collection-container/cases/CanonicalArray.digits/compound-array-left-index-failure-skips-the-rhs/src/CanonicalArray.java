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
        int zero = 0;
        try {
            data[1 / zero] += amount();
        } catch (ArithmeticException failure) {
            return data[0];
        }
        return 0;
    }
}
