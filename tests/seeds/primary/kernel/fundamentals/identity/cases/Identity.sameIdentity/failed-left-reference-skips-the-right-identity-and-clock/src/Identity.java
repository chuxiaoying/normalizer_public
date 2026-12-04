import normalizer.intrinsics.N;
final class Snapshot {
    final long created;
    Snapshot(long created) { this.created = created; }
}
class Identity {
    static Snapshot unavailable() {
        throw new IllegalArgumentException();
    }
    static boolean sameIdentity(boolean check) {
        if (!check) return false;
        return unavailable() == new Snapshot(N.currentTimeMillis());
    }
}
