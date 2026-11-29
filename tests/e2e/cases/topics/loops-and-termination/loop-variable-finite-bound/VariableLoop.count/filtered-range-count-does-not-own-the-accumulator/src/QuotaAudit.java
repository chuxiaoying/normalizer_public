class QuotaAudit {
    static int run(int credited) {
        int total = credited;
        /* @normalizer-ir total += count from [0, 5) as step where step >= 2 */
        return total;
    }
}
