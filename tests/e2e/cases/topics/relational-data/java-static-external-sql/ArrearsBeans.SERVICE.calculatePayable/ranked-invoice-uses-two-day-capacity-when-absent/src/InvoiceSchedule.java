import normalizer.intrinsics.N;

class CapacityQuote { int capacity; }
class CapacityPort { native CapacityQuote quote(int accountId); }
// Invoice ids are stable and unique; priorities can tie.
class InvoiceRow { int id; int priority; int units; }

class InvoiceSchedule {
    static final InvoiceSchedule INSTANCE = new InvoiceSchedule(new CapacityPort());
    @N.External private final CapacityPort port;
    InvoiceSchedule(CapacityPort port) { this.port = port; }

    int next(int accountId) {
        CapacityQuote quote = port.quote(accountId);
        int available;
        /* @normalizer-ir available = sum from [0, 2) as day yield quote.capacity */
        InvoiceRow[] invoices;
        /* @normalizer-ir invoices = from invoice as i where i.account_id == accountId
            yield {id: i.id, priority: i.priority, units: i.units} */
        int scheduled;
        /* @normalizer-ir scheduled = first from invoices as i order by i.priority, i.id yield i.units else available */
        return scheduled;
    }
}
