import normalizer.intrinsics.N;

class CanonicalArray {
    static final CanonicalArray INSTANCE = new CanonicalArray();
    @N.EntryState int rejected;
    @N.EntryState int prepared;

    int sized(boolean review, boolean accepted) {
        if (review && !accepted) {
            return (new int[][] {
                new int[] { rejectDeclinedReview() },
                new int[] { prepareSecondRow() }
            }).length;
        }
        return (new int[][] { new int[] { 1 }, new int[] { prepareSecondRow() } }).length;
    }

    private int rejectDeclinedReview() {
        rejected = 1;
        throw new IllegalArgumentException("Review was declined");
    }

    private int prepareSecondRow() {
        prepared = 1;
        return 7;
    }
}
