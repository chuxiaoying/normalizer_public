import normalizer.intrinsics.N;
record Offer(int fee) {}
class Offers {
    static final Offers INSTANCE = new Offers();
    @N.EntryState int offers;
    int sample(Offer[] offers, Offer backup) {
        int base = this.offers;
        Offer selected;
        /* @normalizer-ir selected = choose from offers else backup */
        return base + selected.fee();
    }
}
