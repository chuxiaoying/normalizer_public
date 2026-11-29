import normalizer.intrinsics.N;

class CanonicalArray {
    static int observedAdjustment(int adjustment) {
        N.currentTimeMillis();
        return adjustment;
    }

    static int digits(boolean compact, int adjustment) {
        int[] lanes = {2, 4};
        int address = compact ? 0 : 1;
        if (compact) return lanes.length;
        lanes[address] += observedAdjustment(adjustment);
        return lanes[1];
    }
}
