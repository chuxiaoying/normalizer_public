import normalizer.intrinsics.N;

class Beans { static final Counter ENTRY = new Counter(); }
class Counter {
    @N.EntryState String label;

    String read(String input) {
        Counter alias = this;
        alias.label = input;
        return alias.label;
    }
}
