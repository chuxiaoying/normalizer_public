import normalizer.intrinsics.N;

class Box { int value; }
class Outer { @N.Nullable Box box; }
class Alias {
    @N.EntryState Outer outer;

    int read() {
        Box observed = outer.box;
        if (observed == null) return 0;
        observed.value += 1;
        return observed.value;
    }
}
class Beans {
    static final Alias ENTRY = new Alias();
    static { ENTRY.outer = new Outer(); }
}
