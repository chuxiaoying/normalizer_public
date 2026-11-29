class FlagRow { int priority; int id; boolean enabled; }
class CounterRow { int id; }
class FirstFlag {
    static int earliest(FlagRow[] rows) {
        CounterRow[] counters;
        /* @normalizer-ir counters = from r as stored yield { id: stored.id } */
        int counterCount;
        /* @normalizer-ir counterCount = count from counters as stored */
        int selection;
        /* @normalizer-ir selection = first from rows as row order by row.priority, row.id yield row.priority else 0 */
        return counterCount - selection;
    }
}
