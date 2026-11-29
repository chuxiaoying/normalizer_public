import normalizer.intrinsics.N;

class CanonicalArray {
    static int effect() {
        long clock = N.currentTimeMillis();
        return 5;
    }

    static int digits() {
        int[] data = {7, 8};
        int address = 1;
        data[address + 0] = effect();
        return data[0] * 10 + data[1];
    }
}
