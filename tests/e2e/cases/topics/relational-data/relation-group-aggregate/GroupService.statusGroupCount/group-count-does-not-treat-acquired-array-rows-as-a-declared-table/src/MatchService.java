class QueueRow { int id; }
class MatchService {
    static int run(QueueRow[] approved) {
        QueueRow[] left;
        /* @normalizer-ir left = from approved as row yield { id: row.id } */
        int matching;
        /* @normalizer-ir matching = count groups from left as a by a.id */
        return matching;
    }
}
