class FlagRow { int priority; int id; boolean enabled; }
class FirstFlag {
    static boolean earliest(FlagRow[] rows) {
        boolean selection;
        /* @normalizer-ir selection = first from rows as row order by row.priority, row.id yield row.enabled else false */
        return selection;
    }
}
