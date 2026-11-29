import normalizer.intrinsics.N;

class CreditQuote { int allowance; }
class InvoiceRow { int amount; int credit; }
class CreditPort { native CreditQuote quote(int accountId); }

class InvoiceCredit {
    static final InvoiceCredit INSTANCE = new InvoiceCredit(new CreditPort());
    @N.External private final CreditPort port;
    InvoiceCredit(CreditPort port) { this.port = port; }

    int total(int accountId) {
        CreditQuote quote = port.quote(accountId);
        InvoiceRow[] invoices;
        /* @normalizer-ir
           invoices = from invoice as i
               where i.account_id == accountId
               yield { amount: i.amount, credit: quote.allowance }
        */
        int net;
        /* @normalizer-ir net = sum from invoices as row yield row.amount - row.credit */
        return net;
    }
}
