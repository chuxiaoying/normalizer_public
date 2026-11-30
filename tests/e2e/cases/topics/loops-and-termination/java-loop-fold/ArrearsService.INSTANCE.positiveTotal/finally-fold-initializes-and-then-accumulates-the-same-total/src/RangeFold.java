class RangeFold {
    static int total() {
        try {
            return 99;
        } finally {
            int total;
            /* @normalizer-ir total = sum from [1, 4) */
            /* @normalizer-ir total += sum from [4, 6) */
            return total;
        }
    }
}
