import normalizer.intrinsics.N;
class FlagRow { int priority; int id; boolean enabled; }
class FirstFlag {
    static boolean earliest() {
        FlagRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { priority: b.priority, id: b.id, enabled: b.enabled } */
        @N.Nullable FlagRow chosen;
        /* @normalizer-ir chosen = first from rows as row order by row.priority, row.id yield row else null */
        if (null != chosen) return chosen.enabled;
        return false;
    }
}
