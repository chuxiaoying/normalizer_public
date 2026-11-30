class Fee {
    static int choose(int[] booked, int[] shipped, int matchedFee, int unmatchedFee) {
        if (booked == shipped) return matchedFee;
        return unmatchedFee;
    }
}
