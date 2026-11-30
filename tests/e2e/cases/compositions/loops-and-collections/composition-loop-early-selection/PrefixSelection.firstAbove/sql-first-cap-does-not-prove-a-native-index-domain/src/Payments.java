// stop_rule.id is an immutable unique primary key.
class StopRule { int id; int maximum; }
class Payments {
    static int total(int[] values) {
        StopRule[] rules;
        /* @normalizer-ir rules = from stop_rule as row yield { id: row.id, maximum: row.max_payments } */
        int limit;
        /* @normalizer-ir limit = first from rules as row order by row.id yield row.maximum else 0 */
        int settled;
        /* @normalizer-ir settled = sum from [0,limit) as i yield values[i] */
        return settled;
    }
}
