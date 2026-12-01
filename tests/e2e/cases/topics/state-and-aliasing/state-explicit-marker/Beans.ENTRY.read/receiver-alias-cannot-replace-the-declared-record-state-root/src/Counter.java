import normalizer.intrinsics.N;

class Quota { int units; }
class Beans { static final Counter ENTRY = new Counter(); }
class Counter {
    @N.EntryState Quota quota;

    void read(Quota input) {
        Counter alias = this;
        alias.quota = input;
    }
}
