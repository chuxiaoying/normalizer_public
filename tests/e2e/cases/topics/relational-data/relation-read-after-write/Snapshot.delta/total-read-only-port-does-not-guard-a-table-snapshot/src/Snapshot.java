import normalizer.intrinsics.N;

class SnapshotRow { int id; }
// The independent quota reader has no failure or bill-table mutation in its contract.
class QuotaReader { native int readQuota(int accountId); }
class Snapshot {
    static final Snapshot INSTANCE = new Snapshot(new QuotaReader());
    @N.External private final QuotaReader quota;
    Snapshot(QuotaReader quota) { this.quota = quota; }

    int delta(int accountId) {
        int allowed = quota.readQuota(accountId);
        SnapshotRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { id: b.id } */
        int count;
        /* @normalizer-ir count = count from rows as r */
        return allowed - count;
    }
}
