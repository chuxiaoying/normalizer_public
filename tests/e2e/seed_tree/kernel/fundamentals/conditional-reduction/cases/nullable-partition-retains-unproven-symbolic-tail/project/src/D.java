import normalizer.intrinsics.N;
class Box { int value; }
class Pair { @N.Nullable Box inner; @N.Nullable Box other; }
class D { @N.EntryState Pair pair;
 int run(boolean flag, boolean fallback, int x) {
if(pair.inner != null ? flag : false) return 1;
if(pair.inner != null && pair.inner.value <= x) return 2; if(pair.inner == null) return 3; if (fallback) return 4; return 5;
 }
}
class Beans { static final D ENTRY = new D(); static { ENTRY.pair = new Pair(); } }
