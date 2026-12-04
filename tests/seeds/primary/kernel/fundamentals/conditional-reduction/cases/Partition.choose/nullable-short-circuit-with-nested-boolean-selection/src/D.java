import normalizer.intrinsics.N;
class Box { int value; }
class Pair { @N.Nullable Box inner; }
class D { @N.EntryState Pair pair;
 int run(boolean flag, boolean fallback) {
if(pair.inner != null ? (flag ? pair.inner.value > 3 : fallback) : false) return 1;
if(pair.inner == null) return 2; return 3;
 }
}
class Beans { static final D ENTRY = new D(); static { ENTRY.pair = new Pair(); } }
