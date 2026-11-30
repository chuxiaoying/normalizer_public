import normalizer.intrinsics.N;

class Line {
    int id;
}

class OrderedMemo {
    static int atOffset(boolean pick) {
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
        if (pick ? left == null : right == null) return 0;
        return (pick ? left : right).id;
    }
}
