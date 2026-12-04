interface Box<T> { int value(); }

class IntBox implements Box<Integer> { public int value() { return 1; } }

class Calc { int compute(Box<Integer, String> b, int x) { return b.value() + x; } }

class ArityDemo {
    static final ArityDemo INSTANCE = new ArityDemo();

    int run(int x) { return new Calc().compute(new IntBox(), x); }
}
