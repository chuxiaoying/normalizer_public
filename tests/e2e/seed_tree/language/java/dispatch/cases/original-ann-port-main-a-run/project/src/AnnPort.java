import normalizer.intrinsics.N;
interface AnnPort { @N.Nullable String get(int x); }
class ImplA implements AnnPort { public String get(int x) { return null; } }
class CalcA { int compute(AnnPort p, int x) { return p.get(x) == null ? 0 : 1; } }
class MainA {
    static final MainA INSTANCE = new MainA();
    int run(int x) { CalcA c = new CalcA(); return c.compute(new ImplA(), x); }
}
