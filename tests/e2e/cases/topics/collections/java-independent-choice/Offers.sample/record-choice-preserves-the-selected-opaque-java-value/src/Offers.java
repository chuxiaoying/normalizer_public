class Offer { Object payload; }
class Offers {
    static Object sample(Offer[] offers, Offer backup) {
        Offer first;
        /* @normalizer-ir first = choose from offers else backup */
        return first.payload;
    }
}
