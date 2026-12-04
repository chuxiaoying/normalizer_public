class Line {
    final long amount;
    Line(long amount) { this.amount = amount; }
}
class HelloWorld {
    static long addOne(long x) {
        var fresh = new Line(x + 1L);
        var field = fresh.amount;
        return field * 2L;
    }
}
