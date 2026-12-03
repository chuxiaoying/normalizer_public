import normalizer.intrinsics.N;

class Line {
    int id;
}

class OrderedMemo {
    static int atOffset(boolean pick, boolean emptyPick) {
        Line[] leftRows;
        /* @normalizer-ir
           leftRows = from bill as row where row.id > 0 yield { id: row.id }
        */
        Line[] rightRows;
        /* @normalizer-ir
           rightRows = from bill as row where row.id < 0 yield { id: row.id }
        */
        @N.Nullable Line left;
        /* @normalizer-ir
           left = first from leftRows as row order by row.id yield row else null
        */
        @N.Nullable Line right;
        /* @normalizer-ir
           right = first from rightRows as row order by row.id yield row else null
        */
        int leftValue;
        /* @normalizer-ir leftValue = first from leftRows as row order by row.id yield row.id else -1 */
        int rightValue;
        /* @normalizer-ir rightValue = first from rightRows as row order by row.id yield row.id else -2 */
        if (emptyPick ? left == null : right == null) return 0;
        return pick ? leftValue : rightValue;
    }
}
