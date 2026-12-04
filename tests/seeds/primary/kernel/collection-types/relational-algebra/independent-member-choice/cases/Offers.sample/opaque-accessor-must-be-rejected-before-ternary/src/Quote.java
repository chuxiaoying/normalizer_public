record Offer(Object payload) {
    boolean read() { return payload; }
}
class Quote {
    static int select(Offer[] offers, Offer fallback) {
        Offer chosen;
        /* @normalizer-ir chosen = choose from offers else fallback */
        return chosen.read() ? 17 : 3;
    }
}
