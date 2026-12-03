class Line {
    int id;
}

class OrderedMemo {
    static int atOffset(boolean pick) {
        Line[] left;
        /* @normalizer-ir left = from bill as row where row.id > 0 order by row.id yield { id: row.id } */
        Line[] right;
        /* @normalizer-ir right = from bill as row where row.id < 0 order by row.id yield { id: row.id } */
        return (pick ? left : right)[0].id;
    }
}
