record Offer(Object payload) {
    int read() { return payload; }
}
class Quote {
    static int select(Offer[] offers, Offer fallback) {
        Offer chosen;
        /* @normalizer-ir chosen = choose from offers else fallback */
        var units = chosen.read();
        return (units = 17);
    }
}
