class MixedTemporal {
    static int settle(int[] options, int[] credits, boolean hasManualQuote, int manualQuote) {
        if (hasManualQuote) {
            int selected;
            /* @normalizer-ir selected = choose from options else manualQuote */
            return selected;
        }
        int availableCredit;
        /* @normalizer-ir availableCredit = sum from credits as credit where credit > 0 yield credit */
        int selected;
        /* @normalizer-ir selected = choose from options else availableCredit */
        return selected;
    }
}
