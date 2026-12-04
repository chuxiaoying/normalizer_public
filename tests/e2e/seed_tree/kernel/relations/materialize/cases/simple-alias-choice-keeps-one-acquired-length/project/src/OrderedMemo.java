class Line { int id; }
class OrderedMemo {
    static int atOffset(boolean pick) {
        Line[] acquired;
        /* @normalizer-ir acquired = from bill as row where row.id > 0 yield { id: row.id } */
        Line[] sameRows = acquired;
        return (pick ? acquired : sameRows).length;
    }
}
