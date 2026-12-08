class Batch {
    static int total(int previous) {
        int quantity = previous;
        /* @normalizer-ir quantity = sum from [0, 2) as index yield 3 */
        return quantity;
    }
}
