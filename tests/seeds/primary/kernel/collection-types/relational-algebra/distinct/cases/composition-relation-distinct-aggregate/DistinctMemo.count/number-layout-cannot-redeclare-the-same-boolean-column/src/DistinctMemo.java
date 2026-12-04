class Flag { boolean enabled; }
class Wrong { int enabled; }

class DistinctMemo {
    static int count(int accountId) {
        Flag[] rows;
        /* @normalizer-ir rows = from bill as b
           where b.account_id == accountId
           yield { enabled: b.enabled }
        */
        Wrong[] wrong;
        /* @normalizer-ir wrong = from bill as b yield { enabled: b.enabled } */
        int result;
        /* @normalizer-ir result = count distinct from rows as row yield row.enabled */
        return result;
    }
}
