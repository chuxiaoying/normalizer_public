import normalizer.intrinsics.N;

class Box { int value; }
class Pair { @N.Nullable Box inner; }

class N160 {
    @N.EntryState Pair pair;

    int run(boolean flag) {
        if (pair.inner == null ? true : (pair.inner.value > 3)) return 1;
        if (pair.inner == null && flag) return 2;
        return 3;
    }
}
class Beans { static final N160 ENTRY = new N160(); static { ENTRY.pair = new Pair(); } }
