class InvoiceRow { int invoiceId; }
class PaymentRow { int invoiceId; }

class InvoiceAudit {
    static int matchedPayments(PaymentRow[] submitted) {
        InvoiceRow[] invoices;
        /* @normalizer-ir invoices = from invoice as row yield { invoiceId: row.invoiceId } */
        PaymentRow[] payments;
        /* @normalizer-ir payments = from submitted as item yield { invoiceId: item.invoiceId } */
        int matches;
        /* @normalizer-ir matches = count from invoices as i join payments as p on i.invoiceId == p.invoiceId */
        return matches;
    }
}
