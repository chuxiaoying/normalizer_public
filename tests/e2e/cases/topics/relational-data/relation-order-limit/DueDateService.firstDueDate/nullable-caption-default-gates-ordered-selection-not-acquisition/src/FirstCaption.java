import normalizer.intrinsics.N;

// The notice table has a unique, stable id; priorities can tie.
class NoticeRow { int priority; int id; String caption; }
class FirstCaption {
    static String earliest(@N.Nullable String fallback) {
        NoticeRow[] rows;
        /* @normalizer-ir rows = from notice as n yield {priority: n.priority, id: n.id, caption: n.caption} */
        if (fallback == null) return "unconfigured";
        String selection;
        /* @normalizer-ir selection = first from rows as row order by row.priority, row.id yield row.caption else fallback */
        return selection;
    }
}
