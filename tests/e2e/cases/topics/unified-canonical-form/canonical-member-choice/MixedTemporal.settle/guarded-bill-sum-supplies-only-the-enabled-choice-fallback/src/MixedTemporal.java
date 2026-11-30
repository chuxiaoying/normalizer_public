class Bill { int amount; }
class MixedTemporal {
    static int settle(int[] options, boolean enabled) {
        int backup = 3;
        if (enabled) {
            Bill[] bills;
            /* @normalizer-ir bills = from bill as b yield { amount: b.amount } */
            int computed;
            /* @normalizer-ir computed = sum from bills as r yield r.amount */
            backup = computed;
        }
        int selected;
        /* @normalizer-ir selected = choose from options else backup */
        return selected;
    }
}
