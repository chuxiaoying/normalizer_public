class Calc {
    int base;

    Calc(int base) {
        int step = helper();
        this(base, step);
    }

    Calc(int base, int step) { this.base = base + step; }

    int use(int x) { return x + base; }

    static int helper() { return 1; }
}

class CalcDemo {
    static final CalcDemo INSTANCE = new CalcDemo();

    int run(int x) { return new Calc(x).use(x); }
}
