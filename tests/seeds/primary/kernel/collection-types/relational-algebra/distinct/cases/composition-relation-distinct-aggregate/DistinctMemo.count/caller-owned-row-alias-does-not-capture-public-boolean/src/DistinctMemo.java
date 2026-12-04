class Flag { boolean enabled; }

class DistinctMemo {
    static int count(Flag[] rows, boolean r) {
        int result;
        /* @normalizer-ir result = count distinct from rows as item where r yield item.enabled */
        return result;
    }
}
