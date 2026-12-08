record Offer(int fee) {}
class Offers {
    static int sample(Offer[] offers, Offer backup) {
        if (offers.length != 0) return 0;
        Offer picked;
        /* @normalizer-ir picked = choose from offers else backup */
        return picked.fee();
    }
}
