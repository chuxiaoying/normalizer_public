class Calc {
    int base;

    Calc(int b) { this(b, 1, 2); }

    Calc(int b, int s) { this.base = b + s; }

    int use(int x) { return x + base; }
}

class CalcDemo {
    static final CalcDemo INSTANCE = new CalcDemo();

    int run(int x) { return new Calc(x).use(x); }
}
