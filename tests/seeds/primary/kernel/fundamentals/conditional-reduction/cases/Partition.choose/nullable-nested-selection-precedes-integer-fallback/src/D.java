import normalizer.intrinsics.N;
class Box { int value; }
class Pair { @N.Nullable Box inner; @N.Nullable Box other; }
class D { @N.EntryState Pair pair;
 int run(boolean flag, boolean fallback, int x) {
if(pair.inner != null ? (flag ? pair.inner.value > 3 : fallback) : false) return 1;
if(pair.inner != null && pair.inner.value <= 3) return 2; if(pair.inner == null) return 3; return 4;
 }
}
class Beans { static final D ENTRY = new D(); static { ENTRY.pair = new Pair(); } }
