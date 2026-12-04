record Line(long amount) {}
class HelloWorld {
    static long addOne(long x) {
        var fresh = new Line(x);
        var field = fresh.amount();
        return field + 1L;
    }
}
