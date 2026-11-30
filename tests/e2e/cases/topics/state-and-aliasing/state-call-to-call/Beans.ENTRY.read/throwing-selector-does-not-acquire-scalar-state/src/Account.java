import normalizer.intrinsics.N;
class Account {
    @N.EntryState int quota;
    int read(int x) {
        return (x / 0 > 0) ? quota : 7;
    }
}
class Beans {
    static final Account ENTRY = new Account();
}
