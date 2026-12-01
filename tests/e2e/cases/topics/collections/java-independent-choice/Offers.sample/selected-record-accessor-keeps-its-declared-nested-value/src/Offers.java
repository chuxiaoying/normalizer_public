class Amount {
    int units;
}

record Offer(Amount amount) {}

class Offers {
    static int sample(Offer[] offers, Offer backup) {
        Offer selected;
        /* @normalizer-ir selected = choose from offers else backup */
        return selected.amount().units;
    }
}
