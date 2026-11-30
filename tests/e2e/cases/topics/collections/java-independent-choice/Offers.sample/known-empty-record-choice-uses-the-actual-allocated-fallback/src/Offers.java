record Offer(int fee) {}
class Offers {
    static int sample(Offer[] offers, int fallbackFee) {
        if (offers.length != 0) return 0;
        Offer backup = new Offer(fallbackFee);
        Offer picked;
        /* @normalizer-ir picked = choose from offers else backup */
        return picked.fee();
    }
}
