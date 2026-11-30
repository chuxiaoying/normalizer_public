class WriteDemo {
    static int run(int accountId) {
        int rows = 0;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId yield { amount: b.amount } */
        return rows;
    }
}
