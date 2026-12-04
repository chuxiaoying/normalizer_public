import normalizer.intrinsics.N;

class Box { int value; }
class Pair { @N.Nullable Box inner; }

class Partition {
    @N.EntryState Pair pair;

    int choose(boolean a, boolean b, boolean flag) {
        if (pair.inner != null &&
            (a ? pair.inner.value > 3 : (b ? pair.inner.value > 7 : flag))) {
            return 1;
        }
        if (pair.inner == null) return 2;
        return 3;
    }
}

class Beans {
    static final Partition ENTRY = new Partition();
    static { ENTRY.pair = new Pair(); }
}
