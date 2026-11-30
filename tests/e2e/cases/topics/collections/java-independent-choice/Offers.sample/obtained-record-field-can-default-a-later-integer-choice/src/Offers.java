record Offer(int price) {}

class Offers {
    static int sample(Offer[] offers, Offer backup, int[] values) {
        Offer selected;
        /* @normalizer-ir selected = choose from offers else backup */
        int price = selected.price();
        int result;
        /* @normalizer-ir result = choose from values else price */
        return result;
    }
}
