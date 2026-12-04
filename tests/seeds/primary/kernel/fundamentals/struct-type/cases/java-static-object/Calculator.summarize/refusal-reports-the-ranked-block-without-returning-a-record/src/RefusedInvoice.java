// Block ids are unique and stable; escalation ranks can tie.
class BlockRow { int id; int escalation; String reason; }
class ReviewReport { int reviewedAmount; }

class RefusedInvoice {
    static ReviewReport describeRefusal() {
        BlockRow[] rows;
        /* @normalizer-ir rows = from invoice_block as b yield {id: b.id, escalation: b.escalation, reason: b.reason} */
        String reason;
        /* @normalizer-ir reason = first from rows as row order by row.escalation, row.id yield row.reason else "Review refused" */
        throw new IllegalArgumentException(reason);
    }
}
