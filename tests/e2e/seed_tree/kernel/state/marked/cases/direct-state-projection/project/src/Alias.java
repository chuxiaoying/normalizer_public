import normalizer.intrinsics.N;

class Box {
    int value;
    int unused;
}

class Alias {
    @N.EntryState
    Box box;

    int read() {
        Box alias = this.box;
        return alias == this.box ? this.box.value : -1;
    }
}

class Beans {
    static final Alias ENTRY = new Alias();
    static {
        ENTRY.box = new Box();
    }
}
