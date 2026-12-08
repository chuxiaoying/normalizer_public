class AccountRow { int id; }
class Entry {
    static long run(AccountRow[] requests, AccountRow[] pending) {
        AccountRow[] left;
        /* @normalizer-ir left = from requests as l where l.id > 0 yield { id: l.id } */
        AccountRow[] right;
        /* @normalizer-ir right = from pending as r where r.id < 10 yield { id: r.id } */
        long tally;
        /* @normalizer-ir tally = count distinct union left.id, right.id */
        return tally;
    }
}
