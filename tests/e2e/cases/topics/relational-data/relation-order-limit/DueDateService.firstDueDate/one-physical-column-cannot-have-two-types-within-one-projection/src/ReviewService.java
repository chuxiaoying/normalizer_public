// review.id is an immutable unique primary key; priority can tie.
class ReviewRow { int id; int ranking; String displayPriority; }
class ReviewService {
    static String run() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { id: r.id, ranking: r.priority, displayPriority: r.priority } */
        String priority;
        /* @normalizer-ir priority = first from rows as row order by row.ranking, row.id yield row.displayPriority else "missing" */
        return priority;
    }
}
