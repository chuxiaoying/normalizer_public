class BatchItem { int id; }
class Batch {
    static int firstId(BatchItem[] incoming) {
        if (incoming.length < 2) return 109;
        return incoming[1].id;
    }
}
