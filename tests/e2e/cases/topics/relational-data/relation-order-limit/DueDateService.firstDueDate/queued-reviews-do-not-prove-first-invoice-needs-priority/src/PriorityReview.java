// Invoice id is unique and stable; ranks can tie.
class InvoiceRow { int id; int rank; int amount; }

class PriorityReview {
    static boolean shouldEscalate(int[] queuedReviewIds) {
        boolean haveReviews = queuedReviewIds.length > 0;
        InvoiceRow[] invoices;
        /* @normalizer-ir invoices = from invoice as row yield {id: row.id, rank: row.rank, amount: row.amount} */
        boolean priority;
        /* @normalizer-ir priority = first from invoices as row
            order by row.rank, row.id yield row.amount > 10 else false */
        return haveReviews & priority;
    }
}
