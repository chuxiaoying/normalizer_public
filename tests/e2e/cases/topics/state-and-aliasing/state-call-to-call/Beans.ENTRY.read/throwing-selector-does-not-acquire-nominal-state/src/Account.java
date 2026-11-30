import normalizer.intrinsics.N;
class Quota { int units; }
class Account {
    @N.EntryState Quota quota;
    int read(int x) {
        return ((x / 0 > 0) ? quota : quota).units;
    }
}
class Beans {
    static final Account ENTRY = new Account();
}
