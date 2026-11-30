record Offer(int fee) {}
record QuotePolicy(Offer standard) {}
class Offers {
    static int sample(Offer[] offers, QuotePolicy policy) {
        if (offers.length != 0) return 0;
        Offer backup = policy.standard();
        Offer picked;
        /* @normalizer-ir picked = choose from offers else backup */
        return picked.fee();
    }
}
