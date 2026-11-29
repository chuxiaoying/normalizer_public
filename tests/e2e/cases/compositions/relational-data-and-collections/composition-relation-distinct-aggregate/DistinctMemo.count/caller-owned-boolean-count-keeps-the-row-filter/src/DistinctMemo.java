class Flag { boolean enabled; }

class DistinctMemo {
    static int count(Flag[] rows) {
        int result;
        /* @normalizer-ir result = count from rows as row where row.enabled yield row.enabled */
        return result;
    }
}
