class QueueRow { int id; }
class MatchService {
    static int run(QueueRow[] approved) {
        QueueRow[] left;
        /* @normalizer-ir left = from approved as row yield { id: row.id } */
        QueueRow[] right;
        /* @normalizer-ir right = from queue as row yield { id: row.id } */
        int matching;
        /* @normalizer-ir matching = count from left as a join right as b on a.id == b.id */
        return matching;
    }
}
