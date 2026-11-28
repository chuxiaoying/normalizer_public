class Points { int points; }

class DistinctMemo {
    static int count() {
        Points[] rows;
        /* @normalizer-ir rows = from bill as b
           where b.enabled == true
           yield { points: b.points }
        */
        int result;
        /* @normalizer-ir result = count distinct from rows as row yield row.points */
        return result;
    }
}
