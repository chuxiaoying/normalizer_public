class FlagRow { int priority; int id; boolean enabled; }
class FirstFlag {
    static boolean earliest(String memo) {
        FlagRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { priority: b.priority, id: b.id, enabled: b.enabled } */
        boolean selection;
        /* @normalizer-ir selection = first from rows as row where memo is null order by row.priority, row.id yield row.enabled else true */
        return selection;
    }
}
