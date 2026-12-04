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
        data[choose(0)] += amount();
        return data[0];
    }
}
