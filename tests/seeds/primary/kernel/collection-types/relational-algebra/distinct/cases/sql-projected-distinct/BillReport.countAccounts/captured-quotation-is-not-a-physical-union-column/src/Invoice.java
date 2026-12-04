class InvoiceRow { int key; }
class QuoteRow { String quote; }
class Invoice {
    static long count(String quote) {
        InvoiceRow[] invoices;
        /* @normalizer-ir invoices = from invoice as i yield {key: i.id} */
        QuoteRow[] quoted;
        /* @normalizer-ir quoted = from invoices as i yield {quote: quote} */
        long count;
        /* @normalizer-ir count = count distinct union quoted.quote, quoted.quote */
        return count;
    }
}
