class Row { int amount; }

class BadArrayTarget {
    static int run(int accountId) {
        int[] rows;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId yield { amount: b.amount } */
        return rows.length;
    }
}
