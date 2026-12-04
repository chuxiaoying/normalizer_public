import normalizer.intrinsics.N;

class Box {
    int value;
}

class Pair {
    Box left;
    Box right;
}

class Alias {
    @N.EntryState
    Pair pair;

    boolean read() {
        return pair.left == pair.right;
    }
}

class Beans {
    static final Alias ENTRY = new Alias();
    static {
        ENTRY.pair = new Pair();
    }
}
