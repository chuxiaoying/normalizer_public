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

    static int digits(int index) {
        int[] data = {2, 7};
        try {
            data[index] += 3;
        } catch (ArrayIndexOutOfBoundsException failure) {
            return -1;
        }
        return data[0] * 10 + data[1];
    }
}
