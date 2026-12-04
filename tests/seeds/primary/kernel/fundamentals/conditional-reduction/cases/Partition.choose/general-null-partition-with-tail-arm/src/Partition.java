import normalizer.intrinsics.N;

class Box { int value; }
class Pair { @N.Nullable Box inner; @N.Nullable Box other; }

class Partition {
    @N.EntryState Pair pair;

    int choose(boolean flag) {
        if (pair.inner != null && pair.inner.value > 3) return 1;
        if (pair.inner == null) return 2;
        if (flag) return 3;
        return 4;
    }
}

class Beans {
    static final Partition ENTRY = new Partition();
    static { ENTRY.pair = new Pair(); }
}
