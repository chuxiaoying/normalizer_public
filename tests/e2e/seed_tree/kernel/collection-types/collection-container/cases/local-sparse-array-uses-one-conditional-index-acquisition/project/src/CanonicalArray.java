import normalizer.intrinsics.N;

class CanonicalArray {
    static int observedSlot() {
        long now = N.currentTimeMillis();
        return 5;
    }

    static int digits(boolean flag, int next) {
        int[] values = new int[1000001];
        int address = flag ? observedSlot() : 1000000;
        values[address] = next;
        return values[5];
    }
}
