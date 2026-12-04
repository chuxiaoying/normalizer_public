class Line {
    final long amount;
    Line(long amount) { this.amount = amount; }
}
class HelloWorld {
    static long addOne(long units) {
        var quote = new var(units + 1L);
        return quote.amount * 2L;
    }
}
