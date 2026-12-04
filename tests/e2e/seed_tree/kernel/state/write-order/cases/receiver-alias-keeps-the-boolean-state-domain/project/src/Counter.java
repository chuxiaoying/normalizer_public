import normalizer.intrinsics.N;

class Beans { static final Counter ENTRY = new Counter(); }
class Counter {
    @N.EntryState boolean ready;

    boolean read(boolean input) {
        Counter alias = this;
        alias.ready = input;
        return alias.ready;
    }
}
