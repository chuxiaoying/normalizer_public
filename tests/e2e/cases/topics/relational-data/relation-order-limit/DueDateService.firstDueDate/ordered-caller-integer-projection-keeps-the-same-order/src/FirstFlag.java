class FlagRow { int priority; int id; boolean enabled; }
class FirstFlag {
    static int earliest(FlagRow[] rows) {
        int selection;
        /* @normalizer-ir selection = first from rows as row order by row.priority, row.id yield row.priority else 0 */
        return selection;
    }
}
