import normalizer.intrinsics.N;

class Line {
    int id;
}

class OrderedMemo {
    static boolean atOffset(boolean pick) {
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
        @N.Nullable Line chosen = pick ? left : right;
        if (pick) return chosen != null;
        return chosen != null;
    }
}
