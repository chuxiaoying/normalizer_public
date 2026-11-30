import normalizer.intrinsics.N;
class Box { int value; }
class Outer { Box box; int reported; }
class Alias {
    @N.EntryState Outer outer;
    int read() {
        int before = outer.box.value;
        int after = outer.box.value;
        outer.reported = after - before;
        return after;
    }
}
class Beans {
    static final Alias ENTRY = new Alias();
    static { ENTRY.outer = new Outer(); }
}
