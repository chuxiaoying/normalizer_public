class Flag { boolean enabled; }

class DistinctMemo {
    static int count(int accountId) {
        Flag[] rows;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId yield { enabled: b.enabled } */
        int result;
        /* @normalizer-ir result = count distinct from rows as row let state = row.enabled yield state */
        return result;
    }
}
