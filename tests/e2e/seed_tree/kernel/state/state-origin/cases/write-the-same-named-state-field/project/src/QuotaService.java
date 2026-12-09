import normalizer.intrinsics.N;

class Quota {
    short units;
}

class QuotaService {
    static final QuotaService INSTANCE = new QuotaService();

    @N.EntryState
    Quota quota = new Quota();

    int difference(Quota quota, short adjustment) {
        int before = quota.units - this.quota.units + adjustment;
        this.quota.units = 7;
        return before;
    }
}
