import normalizer.intrinsics.N;

class Beans { static final Counter ENTRY = new Counter(); }
class Counter {
    @N.EntryState @N.Nullable String label;

    @N.Nullable String read(@N.Nullable String input) {
        Counter alias = this;
        alias.label = input;
        return alias.label;
    }
}
