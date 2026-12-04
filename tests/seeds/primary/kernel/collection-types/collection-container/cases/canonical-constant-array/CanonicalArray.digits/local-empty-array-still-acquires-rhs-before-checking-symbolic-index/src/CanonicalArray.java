import normalizer.intrinsics.N;

class CanonicalArray {
    static int sample() {
        long now = N.currentTimeMillis();
        return 9;
    }

    static int digits(int index) {
        int[] values = new int[0];
        try {
            values[index] = sample();
        } catch (ArrayIndexOutOfBoundsException failure) {
            return 4;
        }
        return 0;
    }
}
