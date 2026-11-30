interface BadIface { default int get(int x) { return x; } }

class ImplB implements BadIface { }

class CalcB { int compute(BadIface p, int x) { return p.get(x); } }

class MainB {
    static final MainB INSTANCE = new MainB();
    int run(int x) { return new CalcB().compute(new ImplB(), x); }
}
