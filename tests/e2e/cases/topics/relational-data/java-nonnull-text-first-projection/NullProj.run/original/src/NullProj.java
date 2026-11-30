import normalizer.intrinsics.N;
class RecNP { int id; @N.Nullable String label; }
class NullProj {
    static String run(int accountId) {
        RecNP[] rows;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId order by b.id yield { id: b.id, label: b.label } */
        String picked;
        /* @normalizer-ir picked = first from rows as r yield r.label else "none" */
        return picked;
    }
}
