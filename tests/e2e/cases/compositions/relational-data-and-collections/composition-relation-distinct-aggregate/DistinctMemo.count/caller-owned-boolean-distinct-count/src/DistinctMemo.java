class Flag { boolean enabled; }

class DistinctMemo {
    static int count(Flag[] rows) {
        int result;
        /* @normalizer-ir result = count distinct from rows as row yield row.enabled */
        return result;
    }
}
