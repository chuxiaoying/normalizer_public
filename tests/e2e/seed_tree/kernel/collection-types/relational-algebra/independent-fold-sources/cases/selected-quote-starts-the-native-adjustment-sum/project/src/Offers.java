record Offer(String code, int price) {}
class Offers {
    static int sample(Offer[] quotes, Offer backup, int[] adjustments) {
        Offer selected;
        /* @normalizer-ir selected = choose from quotes else backup */
        int total = selected.price();
        for (int adjustment : adjustments) total += adjustment;
        return total;
    }
}
