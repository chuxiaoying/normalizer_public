interface Box<T> { int value(); }
class Weight {}

class WeightBox implements Box<Weight> { public int value() { return 1; } }

class Calc { int compute(Box<Weight, String> b, int x) { return b.value() + x; } }

class ArityDemo {
    static final ArityDemo INSTANCE = new ArityDemo();

    int run(int x) { return new Calc().compute(new WeightBox(), x); }
}
