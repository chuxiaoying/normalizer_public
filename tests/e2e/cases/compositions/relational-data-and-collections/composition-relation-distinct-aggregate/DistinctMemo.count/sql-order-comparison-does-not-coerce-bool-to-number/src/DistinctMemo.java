class NoticeRow { boolean sent; }
class DistinctMemo {
    static int count(boolean enabled) {
        NoticeRow[] rows;
        /* @normalizer-ir rows = from notice as r yield { sent: r.sent } */
        int count;
        /* @normalizer-ir count = count from rows as r where r.sent < enabled */
        return count;
    }
}
