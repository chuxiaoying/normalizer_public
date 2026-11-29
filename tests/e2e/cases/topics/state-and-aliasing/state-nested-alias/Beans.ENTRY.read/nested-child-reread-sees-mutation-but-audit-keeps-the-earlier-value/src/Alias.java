import normalizer.intrinsics.N;

class Box { int value; }
class Outer { @N.Nullable Box box; int reported; }
class Alias {
    @N.EntryState Outer outer;

    int read() {
        Box observed = outer.box;
        if (observed == null) return 0;
        int before = outer.box.value;
        observed.value = 9;
        outer.reported = before;
        return outer.box.value;
    }
}
class Beans {
    static final Alias ENTRY = new Alias();
    static { ENTRY.outer = new Outer(); }
}
