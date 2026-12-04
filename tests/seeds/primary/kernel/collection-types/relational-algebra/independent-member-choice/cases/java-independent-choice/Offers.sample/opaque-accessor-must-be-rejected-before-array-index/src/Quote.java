record Offer(Object payload) {
    int read() { return payload; }
}
class Quote {
    static int select(int[] levels, Offer[] offers, Offer fallback) {
        Offer chosen;
        /* @normalizer-ir chosen = choose from offers else fallback */
        return levels[chosen.read()];
    }
}
