class Invoice { int account; }
class InvoiceReport {
    static long accounts(Invoice[] submitted) {
        Invoice[] pending;
        /* @normalizer-ir pending = from submitted as s yield {account: s.account} */
        Invoice[] posted;
        /* @normalizer-ir posted = from posted_invoice as p yield {account: p.account} */
        long count;
        /* @normalizer-ir count = count distinct union pending.account, posted.account */
        return count;
    }
}
