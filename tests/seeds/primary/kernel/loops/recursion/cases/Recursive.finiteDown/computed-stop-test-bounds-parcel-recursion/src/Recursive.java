class Recursive {
    private static int parcelCost(int unpacked) {
        if (unpacked + 1 <= 3) return 5;
        return parcelCost(unpacked - 1) + 2;
    }
    static int finiteDown(boolean extraUnit) {
        return parcelCost(extraUnit ? 6 : 2);
    }
}
