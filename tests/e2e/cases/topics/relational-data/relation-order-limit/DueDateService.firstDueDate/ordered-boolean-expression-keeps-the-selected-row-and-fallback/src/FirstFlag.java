class FlagRow { int priority; int id; boolean enabled; }
class FirstFlag {
    static boolean earliest(FlagRow[] rows, int threshold) {
        boolean selection;
        /* @normalizer-ir selection = first from rows as row order by row.priority, row.id yield row.priority > threshold else true */
        return selection;
    }
}
