import normalizer.intrinsics.N;

class MemoRow { @N.Nullable String memo; }
class ReportContext { int requestId; }
class MemoReport {
    int total;
    @N.Nullable ReportContext attached;
    MemoReport(int total) {
        this.total = total;
    }
}

class MemoSummary {
    static MemoReport summarize(ReportContext allowed, ReportContext context) {
        MemoRow[] rows;
        /* @normalizer-ir rows = from memo_log as m yield {memo: m.memo} */
        if (allowed == context) {
            int groups;
            /* @normalizer-ir groups = count groups from rows as row by row.memo */
            MemoReport report = new MemoReport(groups);
            report.attached = context;
            return report;
        }
        int count;
        /* @normalizer-ir count = count from rows as row yield row.memo */
        return new MemoReport(count);
    }
}
