import normalizer.intrinsics.N;

class CanonicalArray {
    static int effect() {
        long clock = N.currentTimeMillis();
        return 5;
    }

    static int digits() {
        int[] data = {7};
        int zero = 0;
        try {
            data[-1] += effect();
        } catch (ArrayIndexOutOfBoundsException failure) {
            return data[0] + 2;
        }
        return 0;
    }
}
