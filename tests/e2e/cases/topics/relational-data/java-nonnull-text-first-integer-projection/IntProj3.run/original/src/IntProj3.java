import normalizer.intrinsics.N;
class RecIP3 { int id; String label; }
class IntProj3 {
    static String run(int accountId) {
        RecIP3[] rows;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId order by b.id yield { id: b.id, label: b.label } */
        String picked;
        /* @normalizer-ir picked = first from rows as r yield r.id else 0 */
        return picked;
    }
}
