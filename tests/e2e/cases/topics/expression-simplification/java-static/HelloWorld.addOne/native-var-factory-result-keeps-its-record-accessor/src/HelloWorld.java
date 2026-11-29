record Line(long amount) {}
class HelloWorld {
    static Line build(long x) { return new Line(x); }
    static long addOne(long x) {
        var fresh = build(x);
        return fresh.amount();
    }
}
