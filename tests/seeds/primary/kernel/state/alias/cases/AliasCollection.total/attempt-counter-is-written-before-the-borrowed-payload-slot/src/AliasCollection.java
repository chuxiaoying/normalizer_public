import normalizer.intrinsics.N;

class Review { int id; }

class AliasCollection {
    static final AliasCollection INSTANCE = new AliasCollection();
    @N.EntryState int attempts;

    int total(Review[] reviews, int next, int[] values) {
        attempts += reviews.length;
        values[1] = next;
        return values[0];
    }
}
