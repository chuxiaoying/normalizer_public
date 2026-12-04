import normalizer.intrinsics.N;

class PendingContact { @N.Nullable String contact; }
class PostedContact { String contact; }

class BillReport {
    static long countAccounts() {
        PendingContact[] pending;
        /* @normalizer-ir
           pending = from pending_bill as p
               where p.contact_code IS NOT NULL
               yield { contact: p.contact_code }
        */
        PostedContact[] posted;
        /* @normalizer-ir
           posted = from posted_bill as q yield { contact: q.contact_code }
        */
        long contacts;
        /* @normalizer-ir contacts = count distinct union pending.contact, posted.contact */
        return contacts;
    }
}
