import normalizer.intrinsics.N;

class Box { int value; }
class Pair { @N.Nullable Box inner; }

class Partition {
    @N.EntryState Pair pair;

    int choose(boolean flag) {
        if (pair.inner != null && flag) return 1;
        if (pair.inner == null) return 2;
        return 3;
    }
}

class Beans {
    static final Partition ENTRY = new Partition();
    static { ENTRY.pair = new Pair(); }
}
