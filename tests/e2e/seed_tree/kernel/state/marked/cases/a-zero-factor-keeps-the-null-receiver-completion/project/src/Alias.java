import normalizer.intrinsics.N;

class Box { int value; }
class Outer { @N.Nullable Box box; }
class Alias {
    @N.EntryState Outer outer;

    int read() {
        return outer.box.value * 0;
    }
}
class Beans {
    static final Alias ENTRY = new Alias();
    static { ENTRY.outer = new Outer(); }
}
