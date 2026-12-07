record Quote(int base, int total) {
    Quote(int base, int total) {
        this.base = base;
        base = 0;
        this.total = this.base + total;
    }
}
class Demo {
    static int run(int base, int surcharge) {
        return new Quote(base, surcharge).total();
    }
}
