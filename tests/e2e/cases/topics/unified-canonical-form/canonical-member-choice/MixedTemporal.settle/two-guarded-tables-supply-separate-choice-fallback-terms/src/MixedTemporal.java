class Bill { int amount; }

class MixedTemporal {
    static int settle(int[] options, boolean enabled) {
        if (!enabled) return -1;
        Bill[] archived;
        /* @normalizer-ir archived = from archived_bill as a yield { amount: a.amount } */
        Bill[] current;
        /* @normalizer-ir current = from bill as b yield { amount: b.amount } */
        int archiveTotal;
        /* @normalizer-ir archiveTotal = sum from archived as r yield r.amount */
        int currentTotal;
        /* @normalizer-ir currentTotal = sum from current as r yield r.amount */
        int difference = archiveTotal - currentTotal;
        int selected;
        /* @normalizer-ir selected = choose from options else difference */
        return selected;
    }
}
