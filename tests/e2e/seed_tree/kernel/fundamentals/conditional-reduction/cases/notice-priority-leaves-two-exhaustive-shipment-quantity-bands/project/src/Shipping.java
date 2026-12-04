import normalizer.intrinsics.N;

class Notice { int code; }
class Account { @N.Nullable Notice notice; }

class Shipping {
    @N.EntryState Account account;

    int quote(int units, boolean urgent) {
        if (account.notice != null && (account.notice.code > 77 ? units > 3 : urgent)) return 9;
        if (account.notice == null) return 15;
        if (units > 3) return 11;
        if (units < 4) return 13;
        throw new RuntimeException("unpriced shipment");
    }
}

class Beans {
    static final Shipping ENTRY = new Shipping();
    static { ENTRY.account = new Account(); }
}
