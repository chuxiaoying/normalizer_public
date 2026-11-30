record Offer(Object payload) {
    int read() { return payload; }
}
class Quote {
    static int select(Offer[] offers, Offer fallback) {
        Offer chosen;
        /* @normalizer-ir chosen = choose from offers else fallback */
        int[] levels = new int[chosen.read()];
        return levels.length;
    }
}
